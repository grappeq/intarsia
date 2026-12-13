//! Serves the built app and one shared tool file.
//!
//! ```text
//! inlay-server --web web/dist --data data
//! ```
//!
//! The app's pages are the files of `--web`; the tool list is `tools.json`
//! in `--data`, read and written through the API under `/api` (`api.rs`,
//! described in `docs/api.md`). The page finds the API at start and then
//! keeps its tool list there, in place of the browser's own storage.

mod api;
mod http;
mod store;

use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use api::{Api, Request, Response};

const USAGE: &str = "\
inlay-server: the Intarsia app with one shared tool file

  --web <folder>    the built app (web/dist). Without it, only the API is served.
  --data <folder>   where tools.json and its backups are kept (default: data)
  --host <address>  the address to listen on (default: 127.0.0.1)
  --port <number>   (default: 8000)
  --any-host        answer whatever name the server is reached by. Needed behind
                    a proxy or on a network; see the README for what it opens.
  --health          ask the server on --port of this machine whether it is up,
                    and exit with 0 if it is. For a container's health check.

Each has an environment variable too: INTARSIA_WEB, INTARSIA_DATA, INTARSIA_HOST,
INTARSIA_PORT, and INTARSIA_ANY_HOST=1. The older INLAY_ names of these still work
when the INTARSIA_ one is not set.";

struct Settings {
    web: Option<PathBuf>,
    data: PathBuf,
    host: String,
    port: u16,
    any_host: bool,
    health: bool,
}

/// The value of an environment variable: `INTARSIA_<name>`, else the older
/// `INLAY_<name>`. An empty value counts as not set. Returns the name read too.
fn read_env(get: &dyn Fn(&str) -> Option<String>, name: &str) -> Option<(String, String)> {
    ["INTARSIA_", "INLAY_"].iter().find_map(|prefix| {
        let var = format!("{prefix}{name}");
        get(&var).filter(|v| !v.is_empty()).map(|v| (var, v))
    })
}

fn settings() -> Result<Settings, String> {
    settings_from(&|name| std::env::var(name).ok(), std::env::args().skip(1))
}

fn settings_from(
    get: &dyn Fn(&str) -> Option<String>,
    args: impl Iterator<Item = String>,
) -> Result<Settings, String> {
    let env = |name: &str| read_env(get, name).map(|(_, v)| v);
    let mut out = Settings {
        web: env("WEB").map(PathBuf::from),
        data: env("DATA").map_or_else(|| PathBuf::from("data"), PathBuf::from),
        host: env("HOST").unwrap_or_else(|| "127.0.0.1".into()),
        port: match read_env(get, "PORT") {
            Some((var, port)) => port
                .parse()
                .map_err(|_| format!("{var}: {port} is not a port"))?,
            None => 8000,
        },
        any_host: env("ANY_HOST").is_some_and(|v| v == "1"),
        health: false,
    };
    let mut args = args;
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or_else(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--web" => out.web = Some(PathBuf::from(value()?)),
            "--data" => out.data = PathBuf::from(value()?),
            "--host" => out.host = value()?,
            "--port" => {
                let port = value()?;
                out.port = port.parse().map_err(|_| format!("{port} is not a port"))?;
            }
            "--any-host" => out.any_host = true,
            "--health" => out.health = true,
            "--help" | "-h" => return Err(String::new()),
            other => return Err(format!("{other} is not an option")),
        }
    }
    Ok(out)
}

fn main() {
    let settings = match settings() {
        Ok(settings) => settings,
        Err(problem) => {
            if !problem.is_empty() {
                eprintln!("{problem}\n");
            }
            eprintln!("{USAGE}");
            std::process::exit(if problem.is_empty() { 0 } else { 2 });
        }
    };
    if settings.health {
        std::process::exit(if is_up(settings.port) { 0 } else { 1 });
    }
    let empty = inlay_core::tools::library_to_file_json(&Default::default());
    let store = match store::Store::open(&settings.data, &empty) {
        Ok(store) => store,
        Err(e) => {
            eprintln!(
                "The data folder {} cannot be used: {e}",
                settings.data.display()
            );
            std::process::exit(1);
        }
    };
    if let Some(web) = &settings.web {
        if !web.join("index.html").is_file() {
            eprintln!(
                "{} has no index.html: build the app first (npm run build in web).",
                web.display()
            );
            std::process::exit(1);
        }
    }
    let address = format!("{}:{}", settings.host, settings.port);
    let listener = match std::net::TcpListener::bind(&address) {
        Ok(listener) => listener,
        Err(e) => {
            eprintln!("Cannot listen on {address}: {e}");
            std::process::exit(1);
        }
    };
    eprintln!(
        "inlay-server on http://{address}, tool file {}",
        store.path().display()
    );
    let api = Arc::new(Api::new(store, settings.any_host));
    let web = Arc::new(settings.web);
    // Each connection on a thread of its own: a client that stops in the
    // middle of its request, or a request that ends in a panic, holds up
    // and takes down nothing else. Past MAX_OPEN the newest is turned away.
    let open = Arc::new(AtomicUsize::new(0));
    for stream in listener.incoming() {
        let Ok(stream) = stream else { continue };
        let held = Held::of(&open);
        if open.load(Ordering::Relaxed) > MAX_OPEN {
            continue;
        }
        let (api, web) = (api.clone(), web.clone());
        let _ = std::thread::Builder::new().spawn(move || {
            let _held = held;
            if let Ok(connection) = http::Connection::new(stream) {
                serve(connection, &api, web.as_deref());
            }
        });
    }
}

/// The most connections served at once.
const MAX_OPEN: usize = 512;

/// One connection among those open, for as long as this is held.
struct Held(Arc<AtomicUsize>);

impl Held {
    fn of(open: &Arc<AtomicUsize>) -> Held {
        open.fetch_add(1, Ordering::Relaxed);
        Held(open.clone())
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

/// Whether a server on this machine answers `/api/health`.
fn is_up(port: u16) -> bool {
    use std::io::Write;
    use std::time::Duration;
    let ask = || -> std::io::Result<String> {
        let address = std::net::SocketAddr::from(([127, 0, 0, 1], port));
        let mut stream = std::net::TcpStream::connect_timeout(&address, Duration::from_secs(3))?;
        stream.set_read_timeout(Some(Duration::from_secs(3)))?;
        stream.write_all(b"GET /api/health HTTP/1.0\r\nHost: localhost\r\n\r\n")?;
        let mut answer = String::new();
        stream.read_to_string(&mut answer)?;
        Ok(answer)
    };
    ask().is_ok_and(|answer| {
        answer.starts_with("HTTP/1.0 200") || answer.starts_with("HTTP/1.1 200")
    })
}

fn serve(mut connection: http::Connection, api: &Api, web: Option<&Path>) {
    let head = match connection.head() {
        Ok(head) => head,
        Err(http::Refused::Gone) => return,
        Err(http::Refused::Status(status, why)) => {
            eprintln!("? ? {status}");
            let headers = [("Content-Type", "text/plain; charset=utf-8")];
            return connection.respond(status, &headers, why.as_bytes(), false);
        }
    };
    let method = head.method.clone();
    let (path, query) = head.target.split_once('?').unwrap_or((&head.target, ""));

    let response = if let Some(refused) = api.refuse_host(head.header("host")) {
        refused
    } else if path == "/api" || path.starts_with("/api/") {
        let limit = Api::body_limit(&method, path);
        match connection.body(&head, limit) {
            Ok(body) => api.handle(&Request {
                method: method.clone(),
                path: path.to_string(),
                query: api::parse_query(query),
                headers: head.headers.clone(),
                body,
            }),
            Err(http::Refused::Gone) => return,
            Err(http::Refused::Status(413, _)) => api::refusal(
                413,
                "too_large",
                &format!("The body may have {limit} bytes at most."),
            ),
            Err(http::Refused::Status(status, why)) => api::refusal(status, "bad_request", why),
        }
    } else if method != "GET" && method != "HEAD" {
        plain(405, "Method not allowed", "text/plain; charset=utf-8")
    } else {
        match web {
            Some(web) => page(web, path, head.header("accept-encoding")),
            None => plain(
                404,
                "This server has no pages, only the API under /api.",
                "text/plain; charset=utf-8",
            ),
        }
    };

    eprintln!("{method} {} {}", printable(path), response.status);
    let fixed = [
        ("Content-Type", response.content_type.as_str()),
        ("X-Content-Type-Options", "nosniff"),
        ("Referrer-Policy", "no-referrer"),
    ];
    let given = response
        .headers
        .iter()
        .map(|(n, v)| (n.as_str(), v.as_str()));
    let headers: Vec<(&str, &str)> = fixed.into_iter().chain(given).collect();
    connection.respond(response.status, &headers, &response.body, method == "HEAD");
}

fn plain(status: u16, text: &str, content_type: &str) -> Response {
    Response {
        status,
        content_type: content_type.into(),
        headers: vec![("Cache-Control".into(), "no-store".into())],
        body: text.as_bytes().to_vec(),
    }
}

/// True when a client that sent this `Accept-Encoding` takes `coding`:
/// it names it, and not with a weight of nothing.
fn accepts(accept: Option<&str>, coding: &str) -> bool {
    accept.unwrap_or("").split(',').any(|entry| {
        let mut parts = entry.split(';').map(str::trim);
        if !parts
            .next()
            .is_some_and(|name| name.eq_ignore_ascii_case(coding))
        {
            return false;
        }
        // q=0, q=0.0 and so on: named to be refused.
        !parts.any(|param| {
            param
                .strip_prefix("q=")
                .or_else(|| param.strip_prefix("Q="))
                .and_then(|q| q.trim().parse::<f64>().ok())
                .is_some_and(|q| q <= 0.0)
        })
    })
}

/// The codings a file of the app may lie ready in beside itself, the
/// smaller first: the name a client asks by, and what the file's name
/// ends in. The build makes them for the large files, the reader of STEP
/// among them, which is 21 MB as it is.
const READY: [(&str, &str); 2] = [("br", "br"), ("gzip", "gz")];

/// A file of the built app. Only a path made of plain names reaches the
/// folder, so nothing outside it can be asked for. `accept` is the
/// request's `Accept-Encoding`: a file that lies ready compressed beside
/// the one asked for is sent in its place to a client that takes it.
fn page(web: &Path, path: &str, accept: Option<&str>) -> Response {
    let not_found = || plain(404, "Not found", "text/plain; charset=utf-8");
    let Some(decoded) = api::decode(path) else {
        return not_found();
    };
    let relative = Path::new(decoded.trim_start_matches('/'));
    if !relative
        .components()
        .all(|c| matches!(c, Component::Normal(_)))
    {
        return not_found();
    }
    let mut file = web.join(relative);
    if file.is_dir() {
        file.push("index.html");
    }
    // What is asked for must be there itself: a compressed file alone
    // answers for nothing.
    if !file.is_file() {
        return not_found();
    }
    let written = std::fs::metadata(&file).and_then(|m| m.modified()).ok();
    let ready = READY.iter().find_map(|(coding, ending)| {
        if !accepts(accept, coding) {
            return None;
        }
        let mut name = file.clone().into_os_string();
        name.push(".");
        name.push(ending);
        let beside = PathBuf::from(name);
        // Older than the file it lies beside, it is of a file that was
        // there before: whoever put their own build of the reader in its
        // place gets that build, not what was made of the one before.
        let made = std::fs::metadata(&beside).and_then(|m| m.modified()).ok();
        match (written, made) {
            (Some(written), Some(made)) if made >= written => {}
            _ => return None,
        }
        std::fs::read(beside).ok().map(|body| (*coding, body))
    });
    let (coding, body) = match ready {
        Some((coding, body)) => (Some(coding), body),
        None => match std::fs::read(&file) {
            Ok(body) => (None, body),
            Err(_) => return not_found(),
        },
    };
    let content_type = match file.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "wasm" => "application/wasm",
        "json" | "map" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        "dxf" | "txt" | "cnc" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    };
    // The build names what is under assets/ by its content, so those
    // never change; everything else is asked for again each time. The
    // reader of STEP files is named by its version and not by its content,
    // so that a build of one's own can be put in its place: it is kept for
    // a day, and no longer.
    let named_by_version = file
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.starts_with("occt-wasm-"));
    let cache = if !relative.starts_with("assets") {
        "no-cache"
    } else if named_by_version {
        "public, max-age=86400"
    } else {
        "public, max-age=31536000, immutable"
    };
    let mut headers = vec![
        ("Cache-Control".to_string(), cache.to_string()),
        // What is sent depends on what the client takes, whichever it got.
        ("Vary".to_string(), "Accept-Encoding".to_string()),
    ];
    if let Some(coding) = coding {
        headers.push(("Content-Encoding".to_string(), coding.to_string()));
    }
    Response {
        status: 200,
        content_type: content_type.into(),
        headers,
        body,
    }
}

/// A request path for the log, with control characters written out so a
/// client cannot put terminal escape sequences into it.
fn printable(path: &str) -> String {
    path.chars()
        .flat_map(|c| {
            if c.is_control() {
                c.escape_default().collect::<Vec<_>>()
            } else {
                vec![c]
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of its own for a test, with these files in it.
    fn web(name: &str, files: &[(&str, &[u8])]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "inlay-server-page-{name}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        for (path, bytes) in files {
            let file = dir.join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, bytes).unwrap();
        }
        dir
    }

    fn header<'a>(response: &'a Response, name: &str) -> Option<&'a str> {
        response
            .headers
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }

    #[test]
    fn a_client_takes_a_coding_it_names_and_does_not_weigh_at_nothing() {
        assert!(accepts(Some("gzip, deflate, br"), "br"));
        assert!(accepts(Some("gzip, deflate, br"), "gzip"));
        assert!(accepts(Some("BR;q=0.8"), "br"));
        assert!(accepts(Some("gzip ; q=1.0 , br;q=0.5"), "gzip"));
        assert!(!accepts(Some("gzip, deflate"), "br"));
        assert!(!accepts(Some("br;q=0, gzip"), "br"));
        assert!(!accepts(Some("br; q=0.000"), "br"));
        assert!(!accepts(Some("brotli"), "br"));
        assert!(!accepts(Some(""), "gzip"));
        assert!(!accepts(None, "gzip"));
        // A star is not taken for a name: the file as it is serves.
        assert!(!accepts(Some("*"), "br"));
    }

    #[test]
    fn a_file_that_lies_ready_compressed_is_sent_to_a_client_that_takes_it() {
        let dir = web(
            "ready",
            &[
                ("assets/reader.wasm", b"the reader as it is"),
                ("assets/reader.wasm.br", b"smallest"),
                ("assets/reader.wasm.gz", b"smaller"),
                ("assets/core.wasm", b"the core as it is"),
                ("assets/core.wasm.gz", b"core, smaller"),
                ("index.html", b"<html></html>"),
            ],
        );
        // The smallest a client takes.
        let both = page(&dir, "/assets/reader.wasm", Some("gzip, deflate, br"));
        assert_eq!((both.status, both.body.as_slice()), (200, &b"smallest"[..]));
        assert_eq!(header(&both, "Content-Encoding"), Some("br"));
        // The type is that of the file asked for, not of what was sent.
        assert_eq!(both.content_type, "application/wasm");
        assert_eq!(header(&both, "Vary"), Some("Accept-Encoding"));
        assert!(header(&both, "Cache-Control")
            .unwrap()
            .contains("immutable"));

        let gzip = page(&dir, "/assets/reader.wasm", Some("gzip"));
        assert_eq!(gzip.body, b"smaller");
        assert_eq!(header(&gzip, "Content-Encoding"), Some("gzip"));
        // Only one coding lies ready: a client that would take the other gets this one.
        let core = page(&dir, "/assets/core.wasm", Some("br, gzip"));
        assert_eq!(core.body, b"core, smaller");
        assert_eq!(header(&core, "Content-Encoding"), Some("gzip"));

        // A client that takes neither, or says nothing, gets the file as it is.
        for accept in [None, Some("identity"), Some("br;q=0, gzip;q=0")] {
            let plain = page(&dir, "/assets/reader.wasm", accept);
            assert_eq!(plain.body, b"the reader as it is", "{accept:?}");
            assert_eq!(header(&plain, "Content-Encoding"), None);
            assert_eq!(header(&plain, "Vary"), Some("Accept-Encoding"));
        }
        // A file with nothing ready beside it is sent as it is.
        let html = page(&dir, "/", Some("gzip, br"));
        assert_eq!(html.body, b"<html></html>");
        assert_eq!(header(&html, "Content-Encoding"), None);
        assert_eq!(header(&html, "Cache-Control"), Some("no-cache"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_compressed_file_older_than_the_file_it_lies_beside_is_not_sent() {
        let dir = web(
            "stale",
            &[
                ("assets/occt-wasm-1.2.3.wasm.br", b"of the build before"),
                ("assets/occt-wasm-1.2.3.wasm.gz", b"of the build before"),
            ],
        );
        // The file itself is written later: a build of one's own, put in
        // the place of the one the compressed files were made of.
        let file = dir.join("assets/occt-wasm-1.2.3.wasm");
        std::fs::write(&file, b"a build of my own").unwrap();
        let later = std::time::SystemTime::now() + std::time::Duration::from_secs(3600);
        std::fs::File::options()
            .write(true)
            .open(&file)
            .unwrap()
            .set_modified(later)
            .unwrap();
        let sent = page(&dir, "/assets/occt-wasm-1.2.3.wasm", Some("br, gzip"));
        assert_eq!(sent.body, b"a build of my own");
        assert_eq!(header(&sent, "Content-Encoding"), None);
        // Made anew after it, they are sent again.
        for ending in ["br", "gz"] {
            let beside = dir.join(format!("assets/occt-wasm-1.2.3.wasm.{ending}"));
            std::fs::write(&beside, b"of my own, smaller").unwrap();
            std::fs::File::options()
                .write(true)
                .open(&beside)
                .unwrap()
                .set_modified(later)
                .unwrap();
        }
        let again = page(&dir, "/assets/occt-wasm-1.2.3.wasm", Some("br, gzip"));
        assert_eq!(again.body, b"of my own, smaller");
        assert_eq!(header(&again, "Content-Encoding"), Some("br"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_reader_is_kept_by_a_browser_for_a_day_and_what_is_named_by_its_content_for_good() {
        let dir = web(
            "kept",
            &[
                ("assets/occt-wasm-1.2.3.wasm", b"reader"),
                ("assets/occt-wasm-1.2.3.js", b"loader"),
                ("assets/index-Ab12Cd34.js", b"app"),
                ("licences/NOTICES.txt", b"notices"),
            ],
        );
        let kept = |path: &str| {
            let response = page(&dir, path, None);
            assert_eq!(response.status, 200, "{path}");
            header(&response, "Cache-Control").unwrap().to_string()
        };
        // Named by its version, so that another build can take its place: not kept for good.
        assert_eq!(
            kept("/assets/occt-wasm-1.2.3.wasm"),
            "public, max-age=86400"
        );
        assert_eq!(kept("/assets/occt-wasm-1.2.3.js"), "public, max-age=86400");
        assert!(kept("/assets/index-Ab12Cd34.js").contains("immutable"));
        assert_eq!(kept("/licences/NOTICES.txt"), "no-cache");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_compressed_file_answers_for_nothing_but_the_file_it_is_of() {
        let dir = web(
            "alone",
            &[
                ("assets/gone.wasm.gz", b"smaller"),
                ("assets/there.wasm", b"as it is"),
            ],
        );
        // The file itself is not there: what lies beside it is not sent for it.
        assert_eq!(page(&dir, "/assets/gone.wasm", Some("gzip")).status, 404);
        // Asked for by its own name it is a file like any other, and not said to be coded.
        let own = page(&dir, "/assets/gone.wasm.gz", Some("gzip"));
        assert_eq!((own.status, own.body.as_slice()), (200, &b"smaller"[..]));
        assert_eq!(header(&own, "Content-Encoding"), None);
        // Nothing outside the folder, and nothing that is not there.
        assert_eq!(page(&dir, "/../secret", Some("gzip")).status, 404);
        assert_eq!(page(&dir, "/assets/none.wasm", Some("gzip")).status, 404);
        assert_eq!(page(&dir, "/assets", Some("gzip")).status, 404);
        let _ = std::fs::remove_dir_all(dir);
    }

    fn from(vars: &[(&str, &str)], args: &[&str]) -> Result<Settings, String> {
        let get = |name: &str| {
            vars.iter()
                .find(|(k, _)| *k == name)
                .map(|(_, v)| v.to_string())
        };
        settings_from(&get, args.iter().map(|a| a.to_string()))
    }

    /// The image sets its own folders, host and port under the old names, so that what a
    /// container is given wins under either name. If this fails, a container started with
    /// INLAY_DATA from before the rename serves an empty folder, or one given INTARSIA_PORT
    /// listens on the image's port.
    #[test]
    fn what_a_container_is_given_wins_over_the_images_own_settings_under_either_name() {
        let dockerfile = include_str!("../../../Dockerfile");
        let line = dockerfile.lines().find(|l| l.starts_with("ENV ")).expect("the image sets its settings");
        let image: Vec<(&str, &str)> = line[4..].split_whitespace().map(|pair| pair.split_once('=').unwrap()).collect();
        assert!(image.iter().all(|(name, _)| name.starts_with("INLAY_")), "{line}");
        assert_eq!(from(&image, &[]).unwrap().data, PathBuf::from("/data"));

        let mut given = image.clone();
        given.push(("INTARSIA_DATA", "/new"));
        given.push(("INTARSIA_PORT", "9001"));
        let s = from(&given, &[]).unwrap();
        assert_eq!((s.data, s.port), (PathBuf::from("/new"), 9001));

        // docker run -e INLAY_DATA=... replaces the image's value of that name.
        let given: Vec<(&str, &str)> = image.iter().map(|&(name, value)| if name == "INLAY_DATA" { (name, "/old") } else { (name, value) }).collect();
        assert_eq!(from(&given, &[]).unwrap().data, PathBuf::from("/old"));
    }

    #[test]
    fn each_variable_is_read_by_its_new_name_its_old_name_and_the_new_wins() {
        for (name, new_val, old_val) in [
            ("WEB", "/new", "/old"),
            ("DATA", "/new", "/old"),
            ("HOST", "1.1.1.1", "2.2.2.2"),
            ("PORT", "9001", "9002"),
        ] {
            let new = format!("INTARSIA_{name}");
            let old = format!("INLAY_{name}");
            let pick = |s: &Settings| match name {
                "WEB" => format!("{:?}", s.web),
                "DATA" => format!("{:?}", s.data),
                "HOST" => s.host.clone(),
                "PORT" => s.port.to_string(),
                _ => unreachable!(),
            };
            let none = pick(&from(&[], &[]).unwrap());
            let only_new = pick(&from(&[(&new, new_val)], &[]).unwrap());
            let only_old = pick(&from(&[(&old, old_val)], &[]).unwrap());
            let both = pick(&from(&[(&old, old_val), (&new, new_val)], &[]).unwrap());
            assert_ne!(only_new, none, "{new} alone");
            assert_eq!(
                only_old,
                pick(&from(&[(&new, old_val)], &[]).unwrap()),
                "{old} alone"
            );
            assert_ne!(only_old, none, "{old} alone");
            assert_eq!(both, only_new, "{new} wins over {old}");
        }
    }

    #[test]
    fn any_host_is_read_by_its_new_name_its_old_name_and_the_new_wins() {
        let any = |vars: &[(&str, &str)]| from(vars, &[]).unwrap().any_host;
        assert!(!any(&[]));
        assert!(any(&[("INTARSIA_ANY_HOST", "1")]));
        assert!(any(&[("INLAY_ANY_HOST", "1")]));
        assert!(!any(&[("INTARSIA_ANY_HOST", "0"), ("INLAY_ANY_HOST", "1")]));
        assert!(any(&[("INTARSIA_ANY_HOST", "1"), ("INLAY_ANY_HOST", "0")]));
    }

    #[test]
    fn an_empty_new_variable_leaves_the_old_one_to_be_read() {
        let s = from(&[("INTARSIA_PORT", ""), ("INLAY_PORT", "9005")], &[]).unwrap();
        assert_eq!(s.port, 9005);
    }

    #[test]
    fn a_bad_port_names_the_variable_that_was_read() {
        let e = from(&[("INLAY_PORT", "x")], &[]).err().unwrap();
        assert!(e.starts_with("INLAY_PORT: x"), "{e}");
        let e = from(&[("INLAY_PORT", "x"), ("INTARSIA_PORT", "y")], &[])
            .err()
            .unwrap();
        assert!(e.starts_with("INTARSIA_PORT: y"), "{e}");
    }

    #[test]
    fn an_option_wins_over_the_environment() {
        let s = from(&[("INTARSIA_PORT", "9001")], &["--port", "9003"]).unwrap();
        assert_eq!(s.port, 9003);
    }

    #[test]
    fn the_usage_names_the_new_variables() {
        assert!(USAGE.contains("INTARSIA_PORT") && USAGE.contains("Intarsia app"));
    }
}
