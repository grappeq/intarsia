//! Spawns the real server (it has no library) and talks HTTP to it.
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

struct Server {
    child: Child,
    port: u16,
    dir: std::path::PathBuf,
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn start(tag: &str) -> Server {
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let dir = std::env::temp_dir().join(format!(
        "inlay_server_projects_{tag}_{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let child = Command::new(env!("CARGO_BIN_EXE_inlay-server"))
        .args(["--data", dir.to_str().unwrap(), "--port", &port.to_string()])
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    for _ in 0..100 {
        if TcpStream::connect(("127.0.0.1", port)).is_ok() {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Server { child, port, dir }
}

fn request(s: &Server, method: &str, path: &str, body: &str) -> (u16, String) {
    let mut c = TcpStream::connect(("127.0.0.1", s.port)).unwrap();
    c.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    let req = format!(
        "{method} {path} HTTP/1.1\r\nHost: localhost\r\nX-Inlay: 1\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    c.write_all(req.as_bytes()).unwrap();
    let mut out = String::new();
    let _ = c.read_to_string(&mut out);
    let status = out.get(9..12).and_then(|s| s.parse().ok()).unwrap_or(0);
    let body = out
        .split_once("\r\n\r\n")
        .map(|x| x.1.to_string())
        .unwrap_or_default();
    (status, body)
}

fn project(id: &str) -> String {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../inlay-core/tests/fixtures/project-v4.json"
    );
    let mut v: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    v["project"]["id"] = id.into();
    v.to_string()
}

fn folder_of(s: &Server, id: &str) -> String {
    let (_, body) = request(s, "GET", "/api/projects", "");
    let v: serde_json::Value = serde_json::from_str(&body).unwrap();
    v["projects"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == id)
        .map(|p| p["folder"].as_str().unwrap().to_string())
        .unwrap()
}

#[test]
fn patching_a_project_without_a_folder_key_does_not_file_it_in_no_folder() {
    let s = start("patch");
    let (status, body) = request(&s, "PUT", "/api/projects/p1?folder=Gifts", &project("p1"));
    assert_eq!(status, 200, "{body}");
    assert_eq!(folder_of(&s, "p1"), "Gifts");
    for body in ["{}", "", r#"{"folder": null}"#] {
        let (status, answer) = request(&s, "PATCH", "/api/projects/p1", body);
        assert_eq!(
            status, 400,
            "PATCH {body:?} answered {status} {answer}: a missing folder is not 'no folder'"
        );
        assert_eq!(
            folder_of(&s, "p1"),
            "Gifts",
            "PATCH {body:?} moved the project"
        );
    }
}

#[test]
fn one_project_file_that_is_not_text_does_not_hide_the_others() {
    let s = start("utf");
    let (status, body) = request(&s, "PUT", "/api/projects/good", &project("good"));
    assert_eq!(status, 200, "{body}");
    // A file saved by hand as UTF-16 (a BOM, then two bytes a character).
    let mut bytes = vec![0xFF, 0xFE];
    for c in "{}".encode_utf16() {
        bytes.extend(c.to_le_bytes());
    }
    std::fs::write(s.dir.join("projects").join("bad.json"), bytes).unwrap();
    let (status, body) = request(&s, "GET", "/api/projects", "");
    assert_eq!(status, 200, "GET /api/projects: {body}");
    assert!(body.contains("\"good\""), "{body}");
    let (status, body) = request(&s, "GET", "/api/folders", "");
    assert_eq!(status, 200, "GET /api/folders: {body}");
    let (status, body) = request(&s, "GET", "/api/projects/good", "");
    assert_eq!(status, 200, "{body}");
}

#[test]
fn a_project_file_that_is_not_text_is_not_written_over() {
    let s = start("overwrite");
    let mut bytes = vec![0xFF, 0xFE];
    for c in "{}".encode_utf16() {
        bytes.extend(c.to_le_bytes());
    }
    let path = s.dir.join("projects").join("bad.json");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, &bytes).unwrap();
    let (status, body) = request(&s, "PUT", "/api/projects/bad", &project("bad"));
    assert_eq!(status, 409, "{body}");
    assert!(body.contains("unreadable"), "{body}");
    assert_eq!(
        std::fs::read(&path).unwrap(),
        bytes,
        "the file was written over"
    );
}
