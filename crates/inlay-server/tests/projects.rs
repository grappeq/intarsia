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

/// One server is started at a time. A port is found by binding to one that
/// is free and letting it go for the server to take: started side by side,
/// two tests could be handed the same port between the one's letting go and
/// its server's taking it, and the second would then talk to the first's
/// server until that test ended, and to nothing after.
static STARTING: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn start(tag: &str) -> Server {
    let _one_at_a_time = STARTING.lock().unwrap_or_else(|held| held.into_inner());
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
    let mut child = Command::new(env!("CARGO_BIN_EXE_inlay-server"))
        .args(["--data", dir.to_str().unwrap(), "--port", &port.to_string()])
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut up = false;
    for _ in 0..200 {
        if TcpStream::connect(("127.0.0.1", port)).is_ok() {
            up = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    // A server that is not there is said here, where it is known why, and
    // not by whichever request is first refused.
    let ended = child.try_wait().unwrap();
    assert!(
        up && ended.is_none(),
        "the server for \"{tag}\" is not listening on port {port}: answered {up}, ended {ended:?}"
    );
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
        "/../inlay-core/tests/fixtures/project-v5.json"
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

/// A request with raw bytes for a body and the headers given, answered
/// as its status, its headers (names in lower case) and its body's bytes.
fn exchange(
    s: &Server,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: &[u8],
) -> (u16, Vec<(String, String)>, Vec<u8>) {
    let mut c = TcpStream::connect(("127.0.0.1", s.port)).unwrap();
    c.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    let mut head = format!("{method} {path} HTTP/1.1\r\nHost: localhost\r\nX-Inlay: 1\r\n");
    for (name, value) in headers {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    if !headers
        .iter()
        .any(|(name, _)| name.eq_ignore_ascii_case("content-length"))
    {
        head.push_str(&format!("Content-Length: {}\r\n", body.len()));
    }
    head.push_str("\r\n");
    c.write_all(head.as_bytes()).unwrap();
    c.write_all(body).unwrap();
    let mut out = Vec::new();
    let _ = c.read_to_end(&mut out);
    let split = out
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .expect("an answer has a head");
    let head = String::from_utf8(out[..split].to_vec()).unwrap();
    let mut lines = head.split("\r\n");
    let status = lines.next().unwrap()[9..12].parse().unwrap();
    let headers = lines
        .filter_map(|line| line.split_once(':'))
        .map(|(n, v)| (n.to_ascii_lowercase(), v.trim().to_string()))
        .collect();
    (status, headers, out[split + 4..].to_vec())
}

fn fingerprint(bytes: &[u8]) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

#[test]
fn a_model_goes_over_the_wire_byte_for_byte_and_comes_back_as_a_file() {
    let s = start("model");
    // Not text: a lone 0xff, a zero, a line break that is half of one.
    let bytes: Vec<u8> = [&b"ISO-10303-21;\r"[..], &[0xff, 0x00, 0xc3, 0x28, b'\n']]
        .concat()
        .repeat(1000);
    let f = fingerprint(&bytes);
    let path = format!("/api/models/{f}");
    let octets = ("Content-Type", "application/octet-stream");
    let (status, _, body) = exchange(&s, "PUT", &path, &[octets], &bytes);
    assert_eq!(status, 200, "{}", String::from_utf8_lossy(&body));
    assert_eq!(
        std::fs::read(s.dir.join("models").join(format!("{f}.step"))).unwrap(),
        bytes
    );

    let (status, headers, body) = exchange(&s, "GET", &path, &[], b"");
    assert_eq!(status, 200);
    assert_eq!(body, bytes);
    let header = |name: &str| {
        headers
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
            .unwrap_or_else(|| panic!("no {name} in {headers:?}"))
    };
    // Never a page of this origin: not a type a browser shows, saved and not
    // opened, and not to be sniffed for another type.
    assert_eq!(header("content-type"), "application/octet-stream");
    assert_eq!(
        header("content-disposition"),
        format!("attachment; filename=\"{f}.step\"")
    );
    assert_eq!(header("x-content-type-options"), "nosniff");
    assert_eq!(header("etag"), format!("\"{f}\""));
    assert_eq!(header("cache-control"), "no-store");
    assert_eq!(header("content-length"), bytes.len().to_string());

    // A body over the limit is refused before it is read.
    let (status, _, body) = exchange(
        &s,
        "PUT",
        &path,
        &[
            octets,
            ("Content-Length", &(64 * 1024 * 1024 + 1).to_string()),
        ],
        b"",
    );
    assert_eq!(status, 413);
    let answer: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(answer["error"]["code"], "too_large");
    assert!(answer["error"]["message"]
        .as_str()
        .unwrap()
        .contains("67108864"));
}
