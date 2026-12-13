use super::*;
use crate::store::tests::Scratch;
use std::time::{Duration, UNIX_EPOCH};

/// A server over a fresh folder that holds the starter set.
struct Served {
    api: Api,
    _scratch: Scratch,
}

fn served() -> Served {
    let scratch = Scratch::new();
    let store = Store::open(
        &scratch.0,
        &library_to_file_json(&inlay_core::starter::library()),
    )
    .unwrap();
    Served {
        api: Api::new(store, false),
        _scratch: scratch,
    }
}

impl Served {
    fn send(&self, method: &str, target: &str, headers: &[(&str, &str)], body: &[u8]) -> Response {
        let (path, query) = target.split_once('?').unwrap_or((target, ""));
        let mut all = vec![("host".to_string(), "localhost:8000".to_string())];
        if method != "GET" {
            all.push(("x-inlay".into(), "1".into()));
            all.push(("content-type".into(), "application/json".into()));
        }
        for (name, value) in headers {
            all.retain(|(n, _)| n != name);
            all.push((name.to_string(), value.to_string()));
        }
        self.api.handle(&Request {
            method: method.into(),
            path: path.into(),
            query: parse_query(query),
            headers: all,
            body: body.to_vec(),
        })
    }

    fn get(&self, target: &str) -> (u16, Value) {
        let response = self.send("GET", target, &[], b"");
        (
            response.status,
            serde_json::from_slice(&response.body).unwrap(),
        )
    }

    fn write(&self, method: &str, target: &str, body: Value) -> (u16, Value) {
        let response = self.send(method, target, &[], body.to_string().as_bytes());
        (
            response.status,
            serde_json::from_slice(&response.body).unwrap(),
        )
    }

    fn token(&self) -> String {
        self.get("/api/tools").1["token"]
            .as_str()
            .unwrap()
            .to_string()
    }

    fn library(&self) -> ToolLibrary {
        let response = self.send("GET", "/api/library", &[], b"");
        library_from_file_json(std::str::from_utf8(&response.body).unwrap()).unwrap()
    }
}

fn code(answer: &Value) -> &str {
    answer["error"]["code"].as_str().unwrap_or("")
}

#[test]
fn the_file_is_read_whole_with_its_token_as_etag() {
    let served = served();
    let response = served.send("GET", "/api/library", &[], b"");
    assert_eq!(response.status, 200);
    let etag = response
        .headers
        .iter()
        .find(|(n, _)| n == "ETag")
        .map(|(_, v)| v.clone())
        .unwrap();
    assert_eq!(etag, format!("\"{}\"", served.token()));
    assert_eq!(served.library().tools.len(), 50);
    // Asked for again by someone who has it: nothing is sent.
    let again = served.send("GET", "/api/library", &[("if-none-match", &etag)], b"");
    assert_eq!(again.status, 304);
    assert!(again.body.is_empty());
}

#[test]
fn tools_are_found_by_words_and_material() {
    let served = served();
    let (_, all) = served.get("/api/tools");
    assert_eq!(all["count"], 50);
    assert_eq!(all["materials"][0], "hardwood");
    let (_, found) = served.get("/api/tools?q=ball+dlc");
    assert_eq!(found["count"], 3);
    assert_eq!(found["tools"][0]["id"], "starter-22");
    assert_eq!(
        found["tools"][0]["displayName"],
        "Ø1 Ball S3.175 2F 38L DLC"
    );
    assert!(found["tools"][0]["rows"]
        .as_array()
        .unwrap()
        .contains(&json!("hardwood")));
    // The kind is found as it is said, and a material narrows the list.
    assert_eq!(served.get("/api/tools?q=thread%20mill").1["count"], 3);
    assert_eq!(served.get("/api/tools?q=drill&material=pcb").1["count"], 12);
    assert_eq!(
        served.get("/api/tools?q=thread%20mill&material=hardwood").1["count"],
        0
    );
    let (status, answer) = served.get("/api/tools?name=x");
    assert_eq!((status, code(&answer)), (400, "bad_request"));
}

#[test]
fn a_tool_is_named_by_id_name_or_shown_name() {
    let served = served();
    for reference in ["starter-04", "Ø3.175×12 1F Upcut", "Ø3.175×12 1F Upcut DLC"] {
        let encoded: String = reference.bytes().map(|b| format!("%{b:02X}")).collect();
        let (status, answer) = served.get(&format!("/api/tools/{encoded}"));
        assert_eq!(status, 200, "{reference}");
        assert_eq!(answer["tool"]["id"], "starter-04");
        assert_eq!(answer["displayName"], "Ø3.175×12 1F Upcut DLC");
        assert_eq!(answer["rows"][0]["row"], "hardwood");
    }
    let (status, answer) = served.get("/api/tools/nothing");
    assert_eq!((status, code(&answer)), (404, "not_found"));
}

#[test]
fn a_patch_changes_what_it_names_and_nothing_else() {
    let served = served();
    let before = served.library();
    let (status, answer) = served.write(
        "PATCH",
        "/api/tools/starter-04",
        json!({
            "token": served.token(),
            "diff": true,
            "patch": {
                "note": "The one for pockets.",
                "coating": null,
                "source": { "url": "https://example.com/bit" },
                "cutting": { "hardwood": { "rpm": 11000 }, "softwood": null },
            },
        }),
    );
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["ok"], true);
    assert_eq!(answer["unchanged"], false);
    assert_eq!(answer["token"], served.token());
    let diff = answer["diff"].as_str().unwrap();
    assert!(
        diff.starts_with("--- a/tools.json\n+++ b/tools.json\n"),
        "{diff}"
    );
    assert!(
        diff.contains("+      \"note\": \"The one for pockets.\""),
        "{diff}"
    );

    let after = served.library();
    let (was, is) = (&before.tools[3], &after.tools[3]);
    assert_eq!(is.note.as_deref(), Some("The one for pockets."));
    assert_eq!(is.coating, None);
    assert_eq!(
        is.source.as_ref().unwrap().url.as_deref(),
        Some("https://example.com/bit")
    );
    assert_eq!(is.cutting.len(), was.cutting.len() - 1);
    assert_eq!(is.cutting[0].rpm, 11000);
    assert_eq!(is.cutting[0].feed, was.cutting[0].feed);
    assert!(is.cutting.iter().all(|c| c.material.key() != "softwood"));
    // Every other tool is as it was.
    for (i, tool) in after.tools.iter().enumerate() {
        if i != 3 {
            assert_eq!(*tool, before.tools[i]);
        }
    }
}

#[test]
fn a_patch_adds_a_row_that_is_not_there() {
    let served = served();
    let row = json!({ "rpm": 12000, "feed": 600, "plunge": 200, "stepover": 1.2, "stepdown": 1.5 });
    let (status, answer) = served.write(
        "PATCH",
        "/api/tools/starter-04",
        json!({ "token": served.token(), "patch": { "cutting": { "hardwood@clearing": row } } }),
    );
    assert_eq!(status, 200, "{answer}");
    let tool = &served.library().tools[3];
    let added = tool.cutting.last().unwrap();
    assert_eq!(
        (added.material.key(), added.profile.as_deref()),
        ("hardwood", Some("clearing"))
    );
    assert_eq!(added.feed, 600.0);
    // A row with numbers missing is not a row.
    let (status, answer) = served.write(
        "PATCH",
        "/api/tools/starter-04",
        json!({ "token": served.token(), "patch": { "cutting": { "softwood@clearing": { "rpm": 9000 } } } }),
    );
    assert_eq!((status, code(&answer)), (400, "bad_request"));
    // A profile the list does not have is refused by the file's own check.
    let (status, answer) = served.write(
        "PATCH",
        "/api/tools/starter-04",
        json!({ "token": served.token(), "patch": { "cutting": { "hardwood@nowhere": row } } }),
    );
    assert_eq!((status, code(&answer)), (422, "invalid"));
}

#[test]
fn a_patch_with_a_misspelt_key_is_refused() {
    let served = served();
    let (status, answer) = served.write(
        "PATCH",
        "/api/tools/starter-04",
        json!({ "token": served.token(), "patch": { "fluteLenght": 14 } }),
    );
    assert_eq!((status, code(&answer)), (400, "bad_request"));
    assert!(answer["error"]["message"]
        .as_str()
        .unwrap()
        .contains("fluteLenght"));
    let (status, _) = served.write(
        "PATCH",
        "/api/tools/starter-04",
        json!({ "token": served.token(), "patch": { "cutting": { "hardwood": { "rmp": 1 } } } }),
    );
    assert_eq!(status, 400);
    let (status, answer) = served.write(
        "PATCH",
        "/api/tools/starter-04",
        json!({ "token": served.token(), "patch": { "id": "another" } }),
    );
    assert_eq!((status, code(&answer)), (400, "bad_request"));
}

#[test]
fn a_change_that_leaves_the_tool_wrong_is_not_written() {
    let served = served();
    let token = served.token();
    let (status, answer) = served.write(
        "PATCH",
        "/api/tools/starter-04",
        json!({ "token": token, "patch": { "diameter": -1 } }),
    );
    assert_eq!((status, code(&answer)), (422, "invalid"));
    assert!(answer["error"]["message"]
        .as_str()
        .unwrap()
        .contains("diameter"));
    assert_eq!(served.token(), token);
    assert_eq!(served.get("/api/backups").1["backups"], json!([]));
}

#[test]
fn a_write_with_an_old_token_is_a_conflict() {
    let served = served();
    let old = served.token();
    let patch = |token: &str| json!({ "token": token, "patch": { "note": "x" } });
    assert_eq!(
        served
            .write("PATCH", "/api/tools/starter-04", patch(&old))
            .0,
        200
    );
    let (status, answer) = served.write("PATCH", "/api/tools/starter-05", patch(&old));
    assert_eq!((status, code(&answer)), (409, "conflict"));
    assert_eq!(answer["error"]["token"], served.token());
    assert_eq!(
        served.library().tools[4].note,
        inlay_core::starter::library().tools[4].note
    );
    // Without any token at all it is not a write.
    let (status, answer) = served.write("PATCH", "/api/tools/starter-05", json!({ "patch": {} }));
    assert_eq!((status, code(&answer)), (400, "bad_request"));
}

#[test]
fn a_dry_run_answers_as_the_write_would_and_writes_nothing() {
    let served = served();
    let token = served.token();
    let (status, answer) = served.write(
        "PATCH",
        "/api/tools/starter-04",
        json!({ "token": token, "dryRun": true, "diff": true, "patch": { "flutes": 2 } }),
    );
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["dryRun"], true);
    assert_eq!(answer["token"], token);
    assert_eq!(answer["tool"]["flutes"], 2);
    assert!(answer["diff"]
        .as_str()
        .unwrap()
        .contains("+      \"flutes\": 2"));
    assert_eq!(served.token(), token);
    assert_eq!(served.library().tools[3].flutes, Some(1));
}

#[test]
fn a_write_keeps_a_backup_that_can_be_put_back() {
    let served = served();
    let first = served.token();
    let (_, answer) = served.write(
        "PATCH",
        "/api/tools/starter-04",
        json!({ "token": first, "patch": { "note": "changed" } }),
    );
    let backup = answer["backup"].as_str().unwrap().to_string();
    let (_, list) = served.get("/api/backups");
    assert_eq!(list["backups"][0]["name"], backup.as_str());
    let kept = served.send("GET", &format!("/api/backups/{backup}"), &[], b"");
    assert_eq!(crate::store::token_of(&kept.body), first);

    // Put back: the file is as it was, and what it replaced is kept in turn.
    let etag = format!("\"{}\"", served.token());
    let response = served.send("PUT", "/api/library", &[("if-match", &etag)], &kept.body);
    assert_eq!(response.status, 200);
    assert_eq!(served.token(), first);
    assert_eq!(
        served.get("/api/backups").1["backups"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    // A change that changes nothing keeps none.
    let (_, answer) = served.write(
        "PATCH",
        "/api/tools/starter-04",
        json!({ "token": first, "patch": { "flutes": 1 } }),
    );
    assert_eq!(answer["unchanged"], true);
    assert_eq!(answer["backup"], Value::Null);
}

#[test]
fn the_whole_file_is_replaced_only_by_a_tool_file() {
    let served = served();
    let etag = format!("\"{}\"", served.token());
    let response = served.send(
        "PUT",
        "/api/library",
        &[("if-match", &etag)],
        b"{\"tools\": []}",
    );
    assert_eq!(response.status, 422);
    let response = served.send("PUT", "/api/library", &[], b"{}");
    assert_eq!(response.status, 400);
    let mut library = served.library();
    library.tools.truncate(2);
    let text = library_to_file_json(&library);
    let stale = served.send(
        "PUT",
        "/api/library",
        &[("if-match", "\"0\"")],
        text.as_bytes(),
    );
    assert_eq!(stale.status, 409);
    let dry = served.send(
        "PUT",
        "/api/library?dryRun=1",
        &[("if-match", &etag)],
        text.as_bytes(),
    );
    assert_eq!(dry.status, 200);
    assert_eq!(served.library().tools.len(), 50);
    let response = served.send(
        "PUT",
        "/api/library",
        &[("if-match", &etag)],
        text.as_bytes(),
    );
    assert_eq!(response.status, 200);
    assert_eq!(served.library().tools.len(), 2);
}

#[test]
fn a_cut_is_logged_at_the_rows_numbers() {
    let served = served();
    let (status, answer) = served.write(
        "POST",
        "/api/tools/starter-04/rows/hardwood/log",
        json!({
            "token": served.token(),
            "entry": { "date": "2026-11-18", "outcome": "failed", "text": "Burnt at the corners." },
        }),
    );
    assert_eq!(status, 200, "{answer}");
    let tool = &served.library().tools[3];
    let row = &tool.cutting[0];
    assert_eq!(row.log.len(), 1);
    assert_eq!(row.log[0].at, Some(row.values()));
    assert_eq!(answer["logged"]["at"]["rpm"], row.rpm);
    // The result counts for the row as it is, and the tool wants a look.
    assert_eq!(answer["rows"][0]["result"]["outcome"], "failed");
    assert_eq!(answer["attention"][0]["kind"], "failed");
    let (_, attention) = served.get("/api/attention");
    assert_eq!(attention["items"][0]["toolId"], "starter-04");

    // Cut at other numbers: those are what is kept.
    let at = json!({ "rpm": 9000, "feed": 300, "plunge": 100, "stepover": 1, "stepdown": 1 });
    let (status, answer) = served.write(
        "POST",
        "/api/tools/starter-04/rows/hardwood/log",
        json!({ "token": served.token(), "entry": { "date": "2026-11-19", "outcome": "ok", "text": "Slower: clean.", "at": at } }),
    );
    assert_eq!(status, 200, "{answer}");
    assert_eq!(
        served.library().tools[3].cutting[0].log[1]
            .at
            .as_ref()
            .unwrap()
            .rpm,
        9000
    );
    // The row's result is still the failure: the second cut was not at its numbers.
    assert_eq!(answer["rows"][0]["result"]["outcome"], "failed");

    let entry = json!({ "date": "18.11.2026", "text": "x" });
    let (status, _) = served.write(
        "POST",
        "/api/tools/starter-04/rows/hardwood/log",
        json!({ "token": served.token(), "entry": entry }),
    );
    assert_eq!(status, 422);
    let (status, answer) = served.write(
        "POST",
        "/api/tools/starter-04/rows/titanium/log",
        json!({ "token": served.token(), "entry": { "date": "2026-11-18", "text": "x" } }),
    );
    assert_eq!((status, code(&answer)), (404, "not_found"));
}

/// A run logged from a project's files, as the page logs it, keeps its
/// minutes and where it came from; only a run goes without a note.
#[test]
fn a_run_is_logged_with_its_minutes_and_source() {
    let served = served();
    let run = json!({ "project": "Chessboard", "step": "Rose", "files": ["Rose - pocket.nc"] });
    let (status, answer) = served.write(
        "POST",
        "/api/tools/starter-04/rows/hardwood/log",
        json!({ "token": served.token(), "entry": { "date": "2026-12-05", "minutes": 11.5, "run": run, "text": "" } }),
    );
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["logged"]["minutes"], 11.5);
    assert_eq!(answer["logged"]["run"]["files"][0], "Rose - pocket.nc");
    let entry = &served.library().tools[3].cutting[0].log[0];
    assert_eq!(
        (entry.minutes, entry.run.as_ref().unwrap().step.as_str()),
        (Some(11.5), "Rose")
    );

    for entry in [
        json!({ "date": "2026-12-05", "text": "" }),
        json!({ "date": "2026-12-05", "minutes": 0, "text": "x" }),
        json!({ "date": "2026-12-05", "run": { "project": "P", "step": "S", "files": [] }, "text": "x" }),
    ] {
        let (status, answer) = served.write(
            "POST",
            "/api/tools/starter-04/rows/hardwood/log",
            json!({ "token": served.token(), "entry": entry }),
        );
        assert_eq!(status, 422, "{answer}");
    }
    // A key a run does not have is named.
    let (status, answer) = served.write(
        "POST",
        "/api/tools/starter-04/rows/hardwood/log",
        json!({ "token": served.token(), "entry": { "date": "2026-12-05", "run": { "project": "P", "step": "S", "files": ["f"], "id": 1 }, "text": "x" } }),
    );
    assert_eq!(status, 400, "{answer}");
}

#[test]
fn a_tool_is_added_after_its_group_and_deleted() {
    let served = served();
    let (status, answer) = served.write(
        "POST",
        "/api/tools",
        json!({
            "token": served.token(),
            "tool": { "name": "Ø6×20 2F", "kind": "flat_end", "diameter": 6, "shankDiameter": 6, "group": "End mills" },
        }),
    );
    assert_eq!(status, 200, "{answer}");
    let id = answer["tool"]["id"].as_str().unwrap().to_string();
    assert_eq!(id.len(), 32);
    let library = served.library();
    // The end mills are the first 21 of the starter set.
    assert_eq!(library.tools[21].id, id);
    assert_eq!(library.tools.len(), 51);

    let (status, answer) = served.write(
        "POST",
        "/api/tools",
        json!({ "token": served.token(), "tool": { "name": "No size", "kind": "flat_end" } }),
    );
    assert_eq!((status, code(&answer)), (400, "bad_request"));

    // A delete can carry its token in If-Match, with no body.
    let etag = format!("\"{}\"", served.token());
    let response = served.send(
        "DELETE",
        &format!("/api/tools/{id}"),
        &[("if-match", &etag), ("content-type", "")],
        b"",
    );
    assert_eq!(response.status, 200);
    let answer: Value = serde_json::from_slice(&response.body).unwrap();
    assert_eq!(answer["deleted"]["name"], "Ø6×20 2F");
    assert_eq!(served.library().tools.len(), 50);
}

#[test]
fn suggestions_are_the_feeds_models() {
    let served = served();
    let (status, answer) = served.get("/api/tools/starter-04/suggestions?row=hardwood");
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["covered"], true);
    let library = served.library();
    let entry = feeds::suggest_entry(
        &library.tools[3],
        "hardwood",
        None,
        feeds::Spindle::default(),
    );
    assert_eq!(answer["combination"], entry.default.as_str());
    assert_eq!(
        answer["suggestion"],
        serde_json::to_value(&entry.combos[&entry.default]).unwrap()
    );
    let (_, all) = served.get("/api/tools/starter-04/suggestions?row=hardwood@clearing&all=1");
    assert!(all["entry"]["combos"].as_object().unwrap().len() >= 20);
    assert_eq!(served.get("/api/tools/starter-04/suggestions").0, 400);
    assert_eq!(
        served
            .get("/api/tools/starter-04/suggestions?row=hardwood@nowhere")
            .0,
        404
    );
}

#[test]
fn the_libraries_for_other_programs_are_what_the_core_writes() {
    let served = served();
    let library = served.library();
    // A tools.yaml is no longer written.
    assert_eq!(
        served
            .send("GET", "/api/export/tools.yaml", &[], b"")
            .status,
        404
    );
    let cam = served.send("GET", "/api/export/cam", &[], b"");
    assert_eq!(
        cam.body,
        makera::write(&makera::build_cam(&library).unwrap().0)
    );
    let fusion = served.send("GET", "/api/export/fusion", &[], b"");
    assert_eq!(
        fusion.body,
        fusion::build_fusion(&library).library.into_bytes()
    );
    assert_eq!(
        served.send("GET", "/api/export/studio", &[], b"").status,
        200
    );
    let (_, summary) = served.get("/api/export");
    // Makera's own bits are in the Makera apps already, and go to neither.
    assert_eq!(summary["exports"][0]["kind"], "cam");
    assert_eq!(summary["exports"][0]["tools"], 0);
    assert_eq!(summary["exports"][2]["kind"], "fusion");
    assert_eq!(summary["exports"][2]["tools"], 50);
    let kinds: Vec<&str> = summary["exports"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["cam", "studio", "fusion"]);
    assert_eq!(served.get("/api/export/other").0, 404);
}

#[test]
fn only_this_servers_own_page_may_write() {
    let served = served();
    let body = json!({ "token": served.token(), "patch": { "note": "x" } }).to_string();
    let send = |headers: &[(&str, &str)]| {
        let response = served.send("PATCH", "/api/tools/starter-04", headers, body.as_bytes());
        let answer: Value = serde_json::from_slice(&response.body).unwrap();
        (response.status, code(&answer).to_string())
    };
    assert_eq!(send(&[("x-inlay", "0")]), (403, "forbidden_origin".into()));
    assert_eq!(
        send(&[("origin", "https://elsewhere.example")]),
        (403, "forbidden_origin".into())
    );
    assert_eq!(
        send(&[("sec-fetch-site", "cross-site")]),
        (403, "forbidden_origin".into())
    );
    assert_eq!(
        send(&[("content-type", "text/plain")]),
        (415, "unsupported_media_type".into())
    );
    assert_eq!(
        send(&[("host", "evil.example")]),
        (403, "forbidden_host".into())
    );
    // Reads are refused under another name too: that is DNS rebinding.
    assert_eq!(
        served
            .send("GET", "/api/tools", &[("host", "evil.example")], b"")
            .status,
        403
    );
    assert_eq!(
        served.library().tools[3].note,
        inlay_core::starter::library().tools[3].note
    );
    // The page itself, as a browser sends it.
    assert_eq!(
        send(&[
            ("origin", "http://localhost:8000"),
            ("sec-fetch-site", "same-origin")
        ])
        .0,
        200
    );
}

#[test]
fn behind_a_proxy_any_host_is_answered() {
    let scratch = Scratch::new();
    let store = Store::open(&scratch.0, &library_to_file_json(&ToolLibrary::default())).unwrap();
    let api = Api::new(store, true);
    let response = api.handle(&Request {
        method: "GET".into(),
        path: "/api/health".into(),
        query: Vec::new(),
        headers: vec![("host".into(), "cnc.example".into())],
        body: Vec::new(),
    });
    assert_eq!(response.status, 200);
}

#[test]
fn a_file_that_cannot_be_read_is_said_and_left_alone() {
    let scratch = Scratch::new();
    let store = Store::open(&scratch.0, "not a tool file").unwrap();
    let served = Served {
        api: Api::new(store, false),
        _scratch: scratch,
    };
    let (status, answer) = served.get("/api/tools");
    assert_eq!((status, code(&answer)), (422, "load_error"));
    let (status, answer) = served.write("POST", "/api/tools", json!({ "token": "x", "tool": {} }));
    assert_eq!(status, 400, "{answer}");
    assert_eq!(served.get("/api/health").0, 200);
}

#[test]
fn the_health_answer_and_the_index_say_the_app_is_intarsia() {
    let served = served();
    let (status, health) = served.get("/api/health");
    assert_eq!(
        (status, health["ok"].clone(), health["app"].clone()),
        (200, json!(true), json!("intarsia"))
    );
    let (_, index) = served.get("/api");
    assert_eq!(index["name"], "intarsia");
    assert!(index["docs"].as_str().unwrap().contains("grappeq/intarsia"));
}

#[test]
fn unknown_paths_and_methods_are_told_apart() {
    let served = served();
    let (status, answer) = served.get("/api/nothing");
    assert_eq!((status, code(&answer)), (404, "not_found"));
    let (status, answer) = served.write("POST", "/api/attention", json!({}));
    assert_eq!((status, code(&answer)), (405, "method_not_allowed"));
    let (_, index) = served.get("/api");
    assert_eq!(index["routes"].as_array().unwrap().len(), ROUTES.len());
}

#[test]
fn paths_and_queries_are_decoded() {
    assert_eq!(decode("%C3%981%C3%973").as_deref(), Some("Ø1×3"));
    assert_eq!(decode("100%").as_deref(), Some("100%"));
    assert_eq!(decode("%ff"), None);
    assert_eq!(
        parse_query("q=flat+two&material=aluminum&x"),
        [
            ("q".to_string(), "flat two".to_string()),
            ("material".into(), "aluminum".into()),
            ("x".into(), "".into())
        ]
    );
    assert_eq!(host_name("localhost:8000"), "localhost");
    assert_eq!(host_name("[::1]:8000"), "::1");
    assert_eq!(host_name("cnc.example"), "cnc.example");
}

#[test]
fn projects_are_kept_listed_and_taken_off() {
    let served = served();
    assert_eq!(served.get("/api/projects").1["projects"], json!([]));
    let mut project = inlay_core::project::project_from_file_json(include_str!(
        "../../../inlay-core/tests/fixtures/project-v2.json"
    ))
    .unwrap();
    project.id = "p-1".into();
    project.name = "A box lid".into();
    let text = inlay_core::project::project_to_file_json(&project);
    let response = served.send("PUT", "/api/projects/p-1", &[], text.as_bytes());
    assert_eq!(
        response.status,
        200,
        "{}",
        String::from_utf8_lossy(&response.body)
    );
    let (_, list) = served.get("/api/projects");
    assert_eq!(list["projects"][0]["id"], "p-1");
    assert_eq!(list["projects"][0]["name"], "A box lid");
    assert!(list["projects"][0]["modified"].as_u64().unwrap() > 0);
    let read = served.send("GET", "/api/projects/p-1", &[], b"");
    assert_eq!(read.body, text.as_bytes());

    // Under another id, or not a project at all, it is not kept.
    assert_eq!(
        served
            .send("PUT", "/api/projects/p-2", &[], text.as_bytes())
            .status,
        400
    );
    assert_eq!(
        served.send("PUT", "/api/projects/p-1", &[], b"{}").status,
        422
    );
    assert_eq!(
        served
            .send(
                "PUT",
                "/api/projects/p-1",
                &[("x-inlay", "")],
                text.as_bytes()
            )
            .status,
        403
    );
    assert_eq!(served.get("/api/projects/p-9").0, 404);
    assert_eq!(served.get("/api/projects/..%2Ftools").0, 404);

    assert_eq!(
        served
            .send("DELETE", "/api/projects/p-1", &[("content-type", "")], b"")
            .status,
        200
    );
    assert_eq!(
        served
            .send("DELETE", "/api/projects/p-1", &[("content-type", "")], b"")
            .status,
        404
    );
    assert_eq!(served.get("/api/projects").1["projects"], json!([]));
}

/// A project with a model's shapes and steps that take their heights from
/// the model is checked by the core it was built with, and kept as sent.
#[test]
fn a_project_with_a_models_shapes_is_kept() {
    let served = served();
    let text = include_str!("../../../inlay-core/tests/fixtures/project-v6-model-shapes.json");
    let response = served.send("PUT", "/api/projects/p1", &[], text.as_bytes());
    assert_eq!(
        response.status,
        200,
        "{}",
        String::from_utf8_lossy(&response.body)
    );
    assert_eq!(
        served.send("GET", "/api/projects/p1", &[], b"").body,
        text.as_bytes()
    );
}

/// The text of a project file with this id and name.
fn project_text(id: &str, name: &str) -> String {
    let mut project = inlay_core::project::project_from_file_json(include_str!(
        "../../../inlay-core/tests/fixtures/project-v2.json"
    ))
    .unwrap();
    project.id = id.into();
    project.name = name.into();
    inlay_core::project::project_to_file_json(&project)
}

#[test]
fn the_list_of_projects_has_a_picture_of_each_drawing() {
    let served = served();
    let text = project_text("p-1", "A box lid");
    assert_eq!(
        served
            .send("PUT", "/api/projects/p-1", &[], text.as_bytes())
            .status,
        200
    );
    let mut blank = inlay_core::project::project_from_file_json(&text).unwrap();
    blank.id = "p-2".into();
    blank.design = None;
    blank.steps.clear();
    let blank = inlay_core::project::project_to_file_json(&blank);
    assert_eq!(
        served
            .send("PUT", "/api/projects/p-2", &[], blank.as_bytes())
            .status,
        200
    );
    let (_, list) = served.get("/api/projects");
    let of = |id: &str| {
        list["projects"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["id"] == id)
            .unwrap()
            .clone()
    };
    let thumb = &of("p-1")["thumb"];
    assert!(
        thumb["w"].as_f64().unwrap() > 0.0 && thumb["h"].as_f64().unwrap() > 0.0,
        "{thumb}"
    );
    assert!(thumb["d"].as_str().unwrap().starts_with('M'), "{thumb}");
    // Without a drawing there is nothing to picture.
    assert_eq!(of("p-2")["thumb"], Value::Null);
}

#[test]
fn projects_are_filed_in_folders_and_moved() {
    let served = served();
    assert_eq!(served.get("/api/projects").1["folders"], json!([]));
    assert_eq!(served.get("/api/folders").1["folders"], json!([]));

    // A new project goes to the folder its first write names.
    let text = project_text("p-1", "A box lid");
    let saved = served.send(
        "PUT",
        "/api/projects/p-1?folder=Gifts%2FChristmas",
        &[],
        text.as_bytes(),
    );
    assert_eq!(saved.status, 200);
    let saved: Value = serde_json::from_slice(&saved.body).unwrap();
    assert_eq!(saved["folder"], "Gifts/Christmas");
    let (_, list) = served.get("/api/projects");
    assert_eq!(list["folders"], json!(["Gifts", "Gifts/Christmas"]));
    assert_eq!(list["projects"][0]["folder"], "Gifts/Christmas");
    assert!(list["projects"][0]["steps"].as_u64().is_some());
    // Saved again, with another folder or with none, it stays where it is.
    for target in ["/api/projects/p-1?folder=Orders", "/api/projects/p-1"] {
        let again = served.send("PUT", target, &[], text.as_bytes());
        let again: Value = serde_json::from_slice(&again.body).unwrap();
        assert_eq!(again["folder"], "Gifts/Christmas", "{target}");
    }
    assert_eq!(
        served.get("/api/projects").1["folders"],
        json!(["Gifts", "Gifts/Christmas"])
    );

    // Moved, it is the same file: the token it is read with has not changed.
    let etag = |served: &Served| {
        let read = served.send("GET", "/api/projects/p-1", &[], b"");
        assert_eq!(read.status, 200);
        let tag = read.headers.iter().find(|(n, _)| n == "ETag").unwrap();
        (tag.1.clone(), read.body)
    };
    let before = etag(&served);
    let (status, moved) = served.write("PATCH", "/api/projects/p-1", json!({ "folder": "Orders" }));
    assert_eq!((status, &moved["folder"]), (200, &json!("Orders")));
    assert_eq!(etag(&served), before);
    assert_eq!(
        served.get("/api/projects").1["projects"][0]["folder"],
        "Orders"
    );
    // A save made over the version read before the move is taken.
    let token = before.0.trim_matches('"').to_string();
    let second = project_text("p-1", "Second");
    let saved = served.send(
        "PUT",
        "/api/projects/p-1",
        &[("if-match", &token)],
        second.as_bytes(),
    );
    assert_eq!(saved.status, 200);
    assert_eq!(
        served.get("/api/projects").1["projects"][0]["folder"],
        "Orders"
    );
    // To no folder.
    let (status, moved) = served.write("PATCH", "/api/projects/p-1", json!({ "folder": "" }));
    assert_eq!((status, &moved["folder"]), (200, &json!("")));

    // What is refused: a project nobody has, a path that is none, a key that is not folder.
    let (status, answer) =
        served.write("PATCH", "/api/projects/p-9", json!({ "folder": "Orders" }));
    assert_eq!((status, code(&answer)), (404, "not_found"));
    for folder in [
        "..",
        "a/../b",
        "a//b",
        "/a",
        ".git",
        "CON",
        "a/b/c/d/e",
        "a\\b",
    ] {
        let (status, answer) =
            served.write("PATCH", "/api/projects/p-1", json!({ "folder": folder }));
        assert_eq!((status, code(&answer)), (400, "bad_request"), "{folder}");
        let target = format!("/api/projects/p-2?folder={}", folder.replace('/', "%2F"));
        let put = served.send("PUT", &target, &[], project_text("p-2", "x").as_bytes());
        assert_eq!(put.status, 400, "{folder}");
    }
    let (status, _) = served.write("PATCH", "/api/projects/p-1", json!({ "folder": 3 }));
    assert_eq!(status, 400);
    let (status, _) = served.write("PATCH", "/api/projects/p-1", json!({ "name": "x" }));
    assert_eq!(status, 400);
    let unguarded = served.send(
        "PATCH",
        "/api/projects/p-1",
        &[("x-inlay", "")],
        b"{\"folder\":\"Orders\"}",
    );
    assert_eq!(unguarded.status, 403);
    // Nothing of that made a folder or a project.
    let (_, list) = served.get("/api/projects");
    assert_eq!(
        list["folders"],
        json!(["Gifts", "Gifts/Christmas", "Orders"])
    );
    assert_eq!(list["projects"].as_array().unwrap().len(), 1);
}

#[test]
fn an_id_in_another_case_and_a_folder_with_other_files_are_refused() {
    let served = served();
    let first = project_text("p-1", "First");
    assert_eq!(
        served
            .send(
                "PUT",
                "/api/projects/p-1?folder=Gifts",
                &[],
                first.as_bytes()
            )
            .status,
        200
    );
    // P-1 beside p-1: on Windows and macOS the two are one file.
    let other = project_text("P-1", "Other");
    let put = served.send("PUT", "/api/projects/P-1", &[], other.as_bytes());
    let answer: Value = serde_json::from_slice(&put.body).unwrap();
    assert_eq!((put.status, code(&answer)), (409, "exists"));
    let read = served.send("GET", "/api/projects/p-1", &[], b"");
    assert_eq!(read.body, first.as_bytes());

    // A folder named in another case is answered as it is spelt on disk.
    let gone = served.send("DELETE", "/api/folders/GIFTS", &[("content-type", "")], b"");
    let gone: Value = serde_json::from_slice(&gone.body).unwrap();
    assert_eq!(
        (&gone["deleted"], &gone["moved"]),
        (&json!("Gifts"), &json!(1))
    );

    // A file of someone else's keeps its folder as it is, and the answer names the file, not the system's error.
    served.write("POST", "/api/folders", json!({ "path": "Notes" }));
    served.write("PATCH", "/api/projects/p-1", json!({ "folder": "Notes" }));
    std::fs::write(served._scratch.0.join("projects/Notes/mine.txt"), "mine").unwrap();
    let left = served.send("DELETE", "/api/folders/Notes", &[("content-type", "")], b"");
    let answer: Value = serde_json::from_slice(&left.body).unwrap();
    assert_eq!((left.status, code(&answer)), (409, "not_empty"));
    assert!(!answer["error"]["message"]
        .as_str()
        .unwrap()
        .contains("os error"));
    assert!(answer["error"]["message"]
        .as_str()
        .unwrap()
        .contains("mine.txt"));
    assert!(served._scratch.0.join("projects/Notes/mine.txt").is_file());
    assert_eq!(
        served.get("/api/projects").1["projects"][0]["folder"],
        "Notes"
    );

    // A folder goes into folders that are not there yet.
    let (status, moved) = served.write(
        "PATCH",
        "/api/folders/Notes",
        json!({ "path": "Kept/Notes" }),
    );
    assert_eq!((status, &moved["folder"]), (200, &json!("Kept/Notes")));
    assert_eq!(
        served.get("/api/projects").1["projects"][0]["folder"],
        "Kept/Notes"
    );
}

#[test]
fn folders_are_made_renamed_and_taken_away() {
    let served = served();
    let (status, made) = served.write("POST", "/api/folders", json!({ "path": "Gifts/Christmas" }));
    assert_eq!((status, &made["folder"]), (201, &json!("Gifts/Christmas")));
    // There already, in whatever case.
    for path in ["Gifts", "gifts/christmas"] {
        let (status, answer) = served.write("POST", "/api/folders", json!({ "path": path }));
        assert_eq!((status, code(&answer)), (409, "exists"), "{path}");
    }
    for path in [json!(""), json!("a/"), json!(".."), json!(7), Value::Null] {
        let (status, answer) = served.write("POST", "/api/folders", json!({ "path": path }));
        assert_eq!((status, code(&answer)), (400, "bad_request"), "{path}");
    }
    assert_eq!(served.write("POST", "/api/folders", json!({})).0, 400);

    for (id, folder) in [("p-1", "Gifts"), ("p-2", "Gifts%2FChristmas"), ("p-3", "")] {
        let target = format!("/api/projects/{id}?folder={folder}");
        let put = served.send("PUT", &target, &[], project_text(id, id).as_bytes());
        assert_eq!(put.status, 200);
    }
    assert_eq!(
        served.get("/api/folders").1["folders"],
        json!([
            { "path": "Gifts", "projects": 1 },
            { "path": "Gifts/Christmas", "projects": 1 }
        ])
    );

    // Renamed, with what is in it; the path is one segment of the URL.
    let (status, renamed) =
        served.write("PATCH", "/api/folders/Gifts", json!({ "path": "Presents" }));
    assert_eq!((status, &renamed["folder"]), (200, &json!("Presents")));
    let folder_of = |id: &str| {
        let (_, list) = served.get("/api/projects");
        let projects = list["projects"].as_array().unwrap().clone();
        let project = projects.into_iter().find(|p| p["id"] == id).unwrap();
        project["folder"].as_str().unwrap().to_string()
    };
    assert_eq!(folder_of("p-1"), "Presents");
    assert_eq!(folder_of("p-2"), "Presents/Christmas");
    // A folder in a folder, moved out to the top.
    let (status, moved) = served.write(
        "PATCH",
        "/api/folders/Presents%2FChristmas",
        json!({ "path": "Christmas" }),
    );
    assert_eq!((status, &moved["folder"]), (200, &json!("Christmas")));
    assert_eq!(folder_of("p-2"), "Christmas");

    let (status, answer) = served.write("PATCH", "/api/folders/Nothing", json!({ "path": "X" }));
    assert_eq!((status, code(&answer)), (404, "not_found"));
    let (status, answer) = served.write(
        "PATCH",
        "/api/folders/Presents",
        json!({ "path": "christmas" }),
    );
    assert_eq!((status, code(&answer)), (409, "exists"));
    let (status, answer) = served.write(
        "PATCH",
        "/api/folders/Presents",
        json!({ "path": "Presents/Inner" }),
    );
    assert_eq!((status, code(&answer)), (400, "bad_request"));
    assert_eq!(
        served
            .write("PATCH", "/api/folders/..", json!({ "path": "X" }))
            .0,
        404
    );

    // Taken away: its projects stay, in no folder.
    let gone = served.send(
        "DELETE",
        "/api/folders/Presents",
        &[("content-type", "")],
        b"",
    );
    assert_eq!(gone.status, 200);
    let gone: Value = serde_json::from_slice(&gone.body).unwrap();
    assert_eq!(gone["moved"], 1);
    assert_eq!(gone["deleted"], "Presents");
    assert_eq!(folder_of("p-1"), "");
    assert_eq!(folder_of("p-3"), "");
    assert_eq!(
        served.get("/api/projects").1["folders"],
        json!(["Christmas"])
    );
    for path in ["Presents", "..", "..%2Fbackups"] {
        let target = format!("/api/folders/{path}");
        let again = served.send("DELETE", &target, &[("content-type", "")], b"");
        assert_eq!(again.status, 404, "{path}");
    }
    assert_eq!(
        served
            .send("DELETE", "/api/folders/Christmas", &[("x-inlay", "")], b"")
            .status,
        403
    );
    // The routes say what they are when asked the wrong way.
    assert_eq!(served.send("PUT", "/api/folders", &[], b"{}").status, 405);
    assert_eq!(served.get("/api/folders/Christmas").0, 405);
}

#[test]
fn settings_are_kept_one_text_per_key() {
    let mut served = served();
    served.api.clock = || UNIX_EPOCH + Duration::from_secs(1);
    assert_eq!(served.get("/api/settings").1, json!({}));
    assert_eq!(
        served
            .write(
                "PUT",
                "/api/settings/machine",
                json!({ "value": "{\"maxRpm\":12000}" })
            )
            .0,
        200
    );
    assert_eq!(
        served
            .write(
                "PUT",
                "/api/settings/lastProjectId",
                json!({ "value": "p-1" })
            )
            .0,
        200
    );
    assert_eq!(
        served.get("/api/settings").1,
        json!({ "machine": "{\"maxRpm\":12000}", "lastProjectId": "p-1", "saved": { "machine": 1000 } })
    );
    assert_eq!(
        served
            .write(
                "PUT",
                "/api/settings/lastProjectId",
                json!({ "value": null })
            )
            .0,
        200
    );
    assert_eq!(
        served.get("/api/settings").1,
        json!({ "machine": "{\"maxRpm\":12000}", "saved": { "machine": 1000 } })
    );
    assert_eq!(
        served
            .write("PUT", "/api/settings/other", json!({ "value": "x" }))
            .0,
        404
    );
    assert_eq!(
        served
            .write("PUT", "/api/settings/machine", json!({ "value": 5 }))
            .0,
        400
    );
}

#[test]
fn a_file_that_cannot_be_read_is_put_right_by_replacing_it() {
    let served = served();
    let (_, good) = served.get("/api/library");
    let good = serde_json::to_string(&good).unwrap();
    std::fs::write(served.api.store.path(), "{").unwrap();

    let (status, body) = served.get("/api/library");
    assert_eq!(
        (status, &body["error"]["code"]),
        (422, &json!("load_error"))
    );
    let token = body["error"]["token"].as_str().unwrap().to_string();
    // One tool cannot be changed in a file that is no tool file.
    let (status, _) = served.write(
        "PATCH",
        "/api/tools/starter-01",
        json!({ "token": token, "patch": { "note": "x" } }),
    );
    assert_eq!(status, 422);
    let put = served.send(
        "PUT",
        "/api/library",
        &[("if-match", "wrong")],
        good.as_bytes(),
    );
    assert_eq!(put.status, 409);
    let put = served.send(
        "PUT",
        "/api/library",
        &[("if-match", &token)],
        good.as_bytes(),
    );
    assert_eq!(put.status, 200, "{}", String::from_utf8_lossy(&put.body));
    assert_eq!(
        served.get("/api/tools").1["tools"]
            .as_array()
            .unwrap()
            .len(),
        50
    );
    // What could not be read is kept all the same.
    assert_eq!(
        served.get("/api/backups").1["backups"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn settings_that_cannot_be_read_are_set_aside() {
    let served = served();
    let settings = served.api.store.path().with_file_name("settings.json");
    std::fs::write(&settings, "not json").unwrap();
    assert_eq!(served.get("/api/settings").0, 422);
    assert_eq!(
        served
            .write("PUT", "/api/settings/machine", json!({ "value": "m" }))
            .0,
        200
    );
    assert_eq!(served.get("/api/settings").1["machine"], json!("m"));
}

#[test]
fn a_synced_setting_is_dated_when_it_changes() {
    let mut served = served();
    let put = |served: &Served, key: &str, value: Value| {
        let target = format!("/api/settings/{key}");
        assert_eq!(
            served.write("PUT", &target, json!({ "value": value })).0,
            200
        );
    };
    served.api.clock = || UNIX_EPOCH + Duration::from_secs(1);
    put(&served, "machine", json!("m"));
    put(&served, "inlayDefaults", json!("d"));
    // What the screens remember changes all the time, and is not synced.
    put(&served, "view", json!("v"));
    served.api.clock = || UNIX_EPOCH + Duration::from_secs(2);
    // Kept again as it is: the date stays. Changed: it moves.
    put(&served, "machine", json!("m"));
    put(&served, "inlayDefaults", json!("d2"));
    assert_eq!(
        served.get("/api/settings").1["saved"],
        json!({ "machine": 1000, "inlayDefaults": 2000 })
    );
    // Copied from another place, it is dated as it is there; a date that is none is refused.
    let copied = json!({ "value": "m3", "saved": 1500 });
    assert_eq!(served.write("PUT", "/api/settings/machine", copied).0, 200);
    assert_eq!(
        served.get("/api/settings").1["saved"]["machine"],
        json!(1500)
    );
    let wrong = json!({ "value": "m4", "saved": "now" });
    assert_eq!(served.write("PUT", "/api/settings/machine", wrong).0, 400);
    // One that never had a date is forgotten as any other.
    put(&served, "view", Value::Null);
    put(&served, "view", json!("v"));
    // Forgotten, its date goes with it; a `saved` that is no object is written anew.
    put(&served, "inlayDefaults", Value::Null);
    put(&served, "machine", Value::Null);
    assert_eq!(served.get("/api/settings").1, json!({ "view": "v" }));
    let settings = served.api.store.path().with_file_name("settings.json");
    std::fs::write(&settings, r#"{"saved":"x","machine":"m"}"#).unwrap();
    put(&served, "machine", json!("m2"));
    assert_eq!(
        served.get("/api/settings").1,
        json!({ "machine": "m2", "saved": { "machine": 2000 } })
    );
}

#[test]
fn a_query_parameter_a_route_does_not_read_is_refused() {
    let served = served();
    let token = served.token();
    let delete = served.send(
        "DELETE",
        "/api/tools/starter-01?dryRun=1",
        &[("if-match", &token), ("content-type", "")],
        b"",
    );
    assert_eq!(delete.status, 400);
    assert_eq!(served.get("/api/tools/starter-01").0, 200);
    assert_eq!(served.get("/api/attention?x=1").0, 400);
    assert_eq!(served.get("/api/tools?q=drill").0, 200);
}

#[test]
fn materials_profiles_and_groups_are_listed_with_what_names_them() {
    let served = served();
    let (status, materials) = served.get("/api/materials");
    assert_eq!(status, 200);
    let keys: Vec<&str> = materials["materials"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["key"].as_str().unwrap())
        .collect();
    assert!(keys.contains(&"aluminum"), "{keys:?}");
    assert!(materials["usedBy"]["aluminum"].as_u64().unwrap() > 0);
    let (status, one) = served.get("/api/materials/aluminum");
    assert_eq!(status, 200);
    assert_eq!(one["material"]["key"], "aluminum");
    assert!(!one["usedBy"].as_array().unwrap().is_empty());
    // Built in, and so known without its entry, which can go though tools
    // name it; then said so.
    let (status, _) = served.write(
        "DELETE",
        "/api/materials/hardwood",
        json!({"token": served.token()}),
    );
    assert_eq!(status, 200);
    let (status, answer) = served.get("/api/materials/hardwood");
    assert_eq!(status, 404);
    assert!(answer["error"]["message"]
        .as_str()
        .unwrap()
        .contains("built in"));
    assert_eq!(served.get("/api/profiles").0, 200);
    assert_eq!(served.get("/api/groups").0, 200);
    assert_eq!(served.get("/api/profiles/nothing").0, 404);
}

#[test]
fn a_material_is_added_changed_and_deleted_one_at_a_time() {
    let served = served();
    let token = served.token();
    let (status, added) = served.write(
        "POST",
        "/api/materials",
        json!({"token": token, "material": {"key": "walnut", "label": "Walnut", "feedsAs": "hardwood"}}),
    );
    assert_eq!(status, 200, "{added}");
    assert_eq!(added["material"]["label"], "Walnut");
    assert_eq!(added["usedBy"], json!([]));
    assert!(added["backup"].is_string());
    let library = served.library();
    assert_eq!(library.materials.last().unwrap().key.key(), "walnut");
    // Added twice, or with a key the model does not have: refused.
    let (status, answer) = served.write(
        "POST",
        "/api/materials",
        json!({"token": served.token(), "material": {"key": "walnut"}}),
    );
    assert_eq!((status, code(&answer)), (400, "bad_request"));
    let (status, answer) = served.write(
        "POST",
        "/api/materials",
        json!({"token": served.token(), "material": {"key": "oak", "lable": "Oak"}}),
    );
    assert_eq!((status, code(&answer)), (400, "bad_request"));
    assert!(answer["error"]["message"]
        .as_str()
        .unwrap()
        .contains("lable"));

    let (status, changed) = served.write(
        "PATCH",
        "/api/materials/walnut",
        json!({"token": served.token(), "patch": {"label": "Black walnut"}, "diff": true}),
    );
    assert_eq!(status, 200, "{changed}");
    assert_eq!(changed["material"]["label"], "Black walnut");
    assert_eq!(changed["material"]["feedsAs"], "hardwood");
    assert!(changed["diff"].as_str().unwrap().contains("Black walnut"));
    let (status, answer) = served.write(
        "PATCH",
        "/api/materials/walnut",
        json!({"token": served.token(), "patch": {"key": "oak"}}),
    );
    assert_eq!((status, code(&answer)), (400, "bad_request"));

    // A material a tool names stays.
    let (status, answer) = served.write(
        "DELETE",
        "/api/materials/aluminum",
        json!({"token": served.token()}),
    );
    assert_eq!((status, code(&answer)), (422, "invalid"));
    assert!(!answer["error"]["ids"].as_array().unwrap().is_empty());
    let (status, deleted) = served.write(
        "DELETE",
        "/api/materials/walnut",
        json!({"token": served.token()}),
    );
    assert_eq!(status, 200, "{deleted}");
    assert_eq!(deleted["deleted"]["key"], "walnut");
    assert!(!served
        .library()
        .materials
        .iter()
        .any(|m| m.key.key() == "walnut"));
}

#[test]
fn a_materials_ramp_angle_is_set_and_checked() {
    let served = served();
    let (status, changed) = served.write(
        "PATCH",
        "/api/materials/aluminum",
        json!({"token": served.token(), "patch": {"rampAngle": 2.5}}),
    );
    assert_eq!(status, 200, "{changed}");
    assert_eq!(changed["material"]["rampAngle"], 2.5);
    let library = served.library();
    let aluminum = library
        .materials
        .iter()
        .find(|m| m.key.key() == "aluminum")
        .unwrap();
    assert_eq!(aluminum.ramp_angle, Some(2.5));
    for angle in [json!(46), json!(-1)] {
        let (status, answer) = served.write(
            "PATCH",
            "/api/materials/aluminum",
            json!({"token": served.token(), "patch": {"rampAngle": angle}}),
        );
        assert_eq!((status, code(&answer)), (422, "invalid"), "{answer}");
        assert!(
            answer["error"]["message"]
                .as_str()
                .unwrap()
                .contains("0 to 45"),
            "{answer}"
        );
    }
    // Taken off again, it is not written.
    let (status, changed) = served.write(
        "PATCH",
        "/api/materials/aluminum",
        json!({"token": served.token(), "patch": {"rampAngle": null}}),
    );
    assert_eq!(status, 200, "{changed}");
    assert!(changed["material"].get("rampAngle").is_none(), "{changed}");
}

#[test]
fn a_profile_is_checked_as_the_app_checks_one() {
    let served = served();
    let (status, added) = served.write(
        "POST",
        "/api/profiles",
        json!({"token": served.token(), "profile": {"key": "finish", "label": "Finishing", "level": "gentle"}, "dryRun": true}),
    );
    assert_eq!(status, 200, "{added}");
    assert_eq!(added["dryRun"], true);
    assert!(served.library().profile("finish").is_none());
    let (status, answer) = served.write(
        "POST",
        "/api/profiles",
        json!({"token": served.token(), "profile": {"key": "Finish!", "label": "Finishing"}}),
    );
    assert_eq!((status, code(&answer)), (422, "invalid"));
    let (status, _) = served.write(
        "POST",
        "/api/profiles",
        json!({"token": served.token(), "profile": {"key": "finish", "label": "Finishing"}}),
    );
    assert_eq!(status, 200);
    // A profile a row is on stays.
    let token = served.token();
    let (status, _) = served.write(
        "PATCH",
        "/api/tools/starter-04",
        json!({"token": token, "patch": {"cutting": {"hardwood@finish": {"rpm": 10000, "feed": 800, "plunge": 200, "stepover": 1, "stepdown": 0.5}}}}),
    );
    assert_eq!(status, 200);
    let (status, answer) = served.write(
        "DELETE",
        "/api/profiles/finish",
        json!({"token": served.token()}),
    );
    assert_eq!((status, code(&answer)), (422, "invalid"));
    assert_eq!(answer["error"]["ids"], json!(["starter-04"]));
    let (_, one) = served.get("/api/profiles/finish");
    assert_eq!(one["usedBy"][0]["id"], "starter-04");
}

#[test]
fn a_group_entry_goes_without_its_tools() {
    let served = served();
    let library = served.library();
    let group = library.groups[0].path.clone();
    let encoded: String = group.bytes().map(|b| format!("%{b:02X}")).collect();
    // Pinned once only.
    let (status, _) = served.write(
        "POST",
        "/api/groups",
        json!({"token": served.token(), "group": {"path": group}}),
    );
    assert_eq!(status, 400);
    let (_, one) = served.get(&format!("/api/groups/{encoded}"));
    assert!(!one["usedBy"].as_array().unwrap().is_empty());
    let (status, _) = served.write(
        "DELETE",
        &format!("/api/groups/{encoded}"),
        json!({"token": served.token()}),
    );
    assert_eq!(status, 200);
    let library = served.library();
    assert!(library.groups.iter().all(|g| g.path != group));
    assert!(library
        .tools
        .iter()
        .any(|t| t.group.as_deref() == Some(group.as_str())));
    let (status, _) = served.write(
        "POST",
        "/api/groups",
        json!({"token": served.token(), "group": {"path": group}}),
    );
    assert_eq!(status, 200);
    // A write with an old token is refused here as for a tool.
    let (status, answer) = served.write(
        "POST",
        "/api/groups",
        json!({"token": "old", "group": {"path": "x"}}),
    );
    assert_eq!((status, code(&answer)), (409, "conflict"));
}

#[test]
fn a_project_saved_elsewhere_is_not_written_over() {
    let served = served();
    let mut project = inlay_core::project::project_from_file_json(include_str!(
        "../../../inlay-core/tests/fixtures/project-v2.json"
    ))
    .unwrap();
    project.id = "p-1".into();
    let first = inlay_core::project::project_to_file_json(&project);
    let saved = served.send("PUT", "/api/projects/p-1", &[], first.as_bytes());
    let token: Value = serde_json::from_slice(&saved.body).unwrap();
    let token = token["token"].as_str().unwrap().to_string();
    let read = served.send("GET", "/api/projects/p-1", &[], b"");
    let etag = read
        .headers
        .iter()
        .find(|(n, _)| n == "ETag")
        .map(|(_, v)| v.clone())
        .unwrap();
    assert_eq!(etag, format!("\"{token}\""));

    // Saved from a second place, over the version it read.
    project.name = "Second".into();
    let second = inlay_core::project::project_to_file_json(&project);
    let response = served.send(
        "PUT",
        "/api/projects/p-1",
        &[("if-match", &etag)],
        second.as_bytes(),
    );
    assert_eq!(response.status, 200);
    // The first place, still on the first version, is refused.
    project.name = "Third".into();
    let third = inlay_core::project::project_to_file_json(&project);
    let response = served.send(
        "PUT",
        "/api/projects/p-1",
        &[("if-match", &etag)],
        third.as_bytes(),
    );
    assert_eq!(response.status, 409);
    let answer: Value = serde_json::from_slice(&response.body).unwrap();
    assert_eq!(code(&answer), "conflict");
    assert_eq!(
        served.send("GET", "/api/projects/p-1", &[], b"").body,
        second.as_bytes()
    );
    // Without If-Match, the last write is kept, as before.
    let response = served.send("PUT", "/api/projects/p-1", &[], third.as_bytes());
    assert_eq!(response.status, 200);
}

#[test]
fn an_item_that_could_not_be_used_is_refused() {
    let served = served();
    let refused = |target: &str, body: Value| {
        let (status, answer) = served.write("POST", target, body);
        (status, code(&answer).to_string())
    };
    let token = served.token();
    // A row on a profile is named material@profile.
    assert_eq!(
        refused(
            "/api/materials",
            json!({"token": token, "material": {"key": "x@y"}})
        )
        .0,
        422
    );
    for feeds_as in ["unobtainium", "mC"] {
        assert_eq!(
            refused(
                "/api/materials",
                json!({"token": token, "material": {"key": "mC", "feedsAs": feeds_as}})
            ),
            (422, "invalid".to_string())
        );
    }
    for path in ["  lead", "trail  ", "x\ny", ".", "a/../b", "a//b"] {
        assert_eq!(
            refused(
                "/api/groups",
                json!({"token": token, "group": {"path": path}})
            ),
            (422, "invalid".to_string()),
            "{path:?}"
        );
    }
    // The token twice, naming two versions.
    let response = served.send(
        "POST",
        "/api/groups",
        &[("if-match", "\"other\"")],
        json!({"token": token, "group": {"path": "Fine"}})
            .to_string()
            .as_bytes(),
    );
    assert_eq!(response.status, 400);
    // A method no path has.
    assert_eq!(served.send("HEAD", "/api/groups", &[], b"").status, 405);
    assert_eq!(served.send("OPTIONS", "/api/nothing", &[], b"").status, 404);
}

const OCTETS: (&str, &str) = ("content-type", "application/octet-stream");

impl Served {
    /// Puts a model's bytes under a fingerprint, as the page sends them.
    fn put_model(&self, fingerprint: &str, bytes: &[u8]) -> (u16, Value) {
        let response = self.send(
            "PUT",
            &format!("/api/models/{fingerprint}"),
            &[OCTETS],
            bytes,
        );
        (
            response.status,
            serde_json::from_slice(&response.body).unwrap(),
        )
    }

    /// The fingerprints of the models kept, as listed.
    fn model_list(&self) -> Vec<String> {
        let (status, list) = self.get("/api/models");
        assert_eq!(status, 200);
        list["models"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| m["fingerprint"].as_str().unwrap().to_string())
            .collect()
    }

    /// What is in the data folder's `models/`.
    fn model_files(&self) -> usize {
        std::fs::read_dir(self._scratch.0.join("models"))
            .unwrap()
            .count()
    }
}

fn header<'a>(response: &'a Response, name: &str) -> Option<&'a str> {
    response
        .headers
        .iter()
        .find(|(n, _)| n == name)
        .map(|(_, v)| v.as_str())
}

/// The text of a project file that places these models, from a project of
/// the present format.
fn placing(id: &str, fingerprints: &[&str]) -> String {
    let mut file: Value = serde_json::from_str(include_str!(
        "../../../inlay-core/tests/fixtures/project-v6.json"
    ))
    .unwrap();
    file["project"]["id"] = id.into();
    file["project"]["design"]["models"] = fingerprints
        .iter()
        .enumerate()
        .map(|(i, f)| {
            json!({ "id": i + 1, "fingerprint": f, "name": "part.step", "up": "+z", "at": [5.0, 5.0], "size": [10.0, 10.0, 5.0] })
        })
        .collect();
    file.to_string()
}

#[test]
fn a_model_is_kept_once_and_read_back_byte_for_byte() {
    let served = served();
    assert!(served.model_list().is_empty());
    // Bytes that are not text: every byte there is, a zero and a lone 0xff among them.
    let bytes: Vec<u8> = (0..=255u8).rev().chain(0..=255u8).collect();
    let fingerprint = crate::store::token_of(&bytes);
    let (status, answer) = served.put_model(&fingerprint, &bytes);
    assert_eq!(status, 200, "{answer}");
    assert_eq!(
        answer,
        json!({ "ok": true, "fingerprint": fingerprint, "size": 512, "kept": true })
    );
    // Put again, nothing is written.
    let path = served
        ._scratch
        .0
        .join("models")
        .join(format!("{fingerprint}.step"));
    let written = std::fs::metadata(&path).unwrap().modified().unwrap();
    let (status, answer) = served.put_model(&fingerprint, &bytes);
    assert_eq!(status, 200);
    assert_eq!(answer["kept"], false);
    assert_eq!(answer["size"], 512);
    assert_eq!(
        std::fs::metadata(&path).unwrap().modified().unwrap(),
        written
    );

    let read = served.send("GET", &format!("/api/models/{fingerprint}"), &[], b"");
    assert_eq!(read.status, 200);
    assert_eq!(read.body, bytes);
    // A file to be saved, never a page.
    assert_eq!(read.content_type, "application/octet-stream");
    assert_eq!(
        header(&read, "Content-Disposition"),
        Some(format!("attachment; filename=\"{fingerprint}.step\"").as_str())
    );
    assert_eq!(
        header(&read, "ETag"),
        Some(format!("\"{fingerprint}\"").as_str())
    );
    assert_eq!(header(&read, "Cache-Control"), Some("no-store"));

    // Listed by fingerprint, with size and time of writing.
    let other = crate::store::token_of(b"ISO-10303-21;");
    assert_eq!(served.put_model(&other, b"ISO-10303-21;").0, 200);
    let mut order = vec![fingerprint.clone(), other.clone()];
    order.sort();
    assert_eq!(served.model_list(), order);
    let (_, list) = served.get("/api/models");
    for listed in list["models"].as_array().unwrap() {
        assert_eq!(listed.as_object().unwrap().len(), 3);
        let size = if listed["fingerprint"] == fingerprint.as_str() {
            512
        } else {
            13
        };
        assert_eq!(listed["size"], size);
        assert!(listed["modified"].as_u64().unwrap() > 1_700_000_000_000);
    }
    // A model not kept.
    let none = crate::store::token_of(b"none");
    let (status, answer) = served.get(&format!("/api/models/{none}"));
    assert_eq!((status, code(&answer)), (404, "not_found"));
}

#[test]
fn a_path_part_that_is_not_a_fingerprint_is_not_found() {
    let served = served();
    let fingerprint = crate::store::token_of(b"part");
    for part in [
        fingerprint.to_uppercase(),
        fingerprint[..63].to_string(),
        format!("{fingerprint}0"),
        format!("{}g", &fingerprint[..63]),
        "..%2F..".to_string(),
        "..%2F..%2Ftools.json".to_string(),
        format!("{fingerprint}.step"),
    ] {
        let path = format!("/api/models/{part}");
        for (method, headers) in [
            ("GET", &[][..]),
            ("PUT", &[OCTETS][..]),
            ("POST", &[][..]),
            ("DELETE", &[][..]),
        ] {
            let response = served.send(method, &path, headers, b"part");
            let answer: Value = serde_json::from_slice(&response.body).unwrap();
            assert_eq!(
                (response.status, code(&answer)),
                (404, "not_found"),
                "{method} {path}"
            );
        }
    }
    // "sweep" is no fingerprint either, but to POST.
    assert_eq!(served.get("/api/models/sweep").0, 404);
    assert_eq!(served.put_model("sweep", b"x").0, 404);
    // A fingerprint with a method it does not have.
    let (status, answer) = served.write("POST", &format!("/api/models/{fingerprint}"), json!({}));
    assert_eq!((status, code(&answer)), (405, "method_not_allowed"));
    assert!(served.model_list().is_empty());
    assert_eq!(served.model_files(), 0);
}

#[test]
fn a_model_that_is_not_what_its_fingerprint_says_is_not_kept() {
    let served = served();
    let fingerprint = crate::store::token_of(b"one");
    let (status, answer) = served.put_model(&fingerprint, b"two");
    assert_eq!((status, code(&answer)), (422, "invalid"), "{answer}");
    let (status, answer) = served.put_model(&fingerprint, b"");
    assert_eq!((status, code(&answer)), (400, "bad_request"), "{answer}");
    assert!(served.model_list().is_empty());
    assert_eq!(served.model_files(), 0);
}

#[test]
fn only_this_servers_own_page_may_put_or_sweep_models() {
    let served = served();
    let bytes = b"a model";
    let fingerprint = crate::store::token_of(bytes);
    let path = format!("/api/models/{fingerprint}");
    let send = |path: &str, method: &str, headers: &[(&str, &str)], body: &[u8]| {
        let response = served.send(method, path, headers, body);
        let answer: Value = serde_json::from_slice(&response.body).unwrap();
        (response.status, code(&answer).to_string())
    };
    let refused = |status: u16, code: &str| (status, code.to_string());
    let forbidden = refused(403, "forbidden_origin");
    let media = refused(415, "unsupported_media_type");
    for headers in [
        vec![OCTETS, ("x-inlay", "0")],
        vec![OCTETS, ("origin", "https://elsewhere.example")],
        vec![OCTETS, ("sec-fetch-site", "cross-site")],
    ] {
        assert_eq!(
            send(&path, "PUT", &headers, bytes),
            forbidden,
            "{headers:?}"
        );
        assert_eq!(
            send("/api/models/sweep", "POST", &headers[1..], b"{}"),
            forbidden,
            "{headers:?}"
        );
    }
    // A model is sent as bytes, and a sweep as JSON.
    assert_eq!(send(&path, "PUT", &[], bytes), media);
    assert_eq!(send(&path, "PUT", &[("content-type", "")], bytes), media);
    assert_eq!(
        send(&path, "PUT", &[("content-type", "text/plain")], bytes),
        media
    );
    assert_eq!(send("/api/models/sweep", "POST", &[OCTETS], b"{}"), media);
    assert_eq!(
        send(&path, "PUT", &[OCTETS, ("host", "evil.example")], bytes),
        refused(403, "forbidden_host")
    );
    assert!(served.model_list().is_empty());
    assert_eq!(served.model_files(), 0);
    // The page itself, as a browser sends it; the type may say more.
    let page = [
        ("content-type", "Application/Octet-Stream; charset=binary"),
        ("origin", "http://localhost:8000"),
        ("sec-fetch-site", "same-origin"),
    ];
    assert_eq!(send(&path, "PUT", &page, bytes).0, 200);
    assert_eq!(served.model_list(), [fingerprint.as_str()]);
    // No query parameters.
    for target in [
        "/api/models?sort=size".to_string(),
        format!("/api/models/{fingerprint}?download=1"),
    ] {
        let (status, answer) = served.get(&target);
        assert_eq!((status, code(&answer)), (400, "bad_request"), "{target}");
    }
}

#[test]
fn a_model_is_as_large_as_one_may_be_and_all_together_are_too() {
    let fingerprint = crate::store::token_of(b"x");
    assert_eq!(
        Api::body_limit("PUT", &format!("/api/models/{fingerprint}")),
        MAX_MODEL_BODY
    );
    assert_eq!(MAX_MODEL_BODY, 64 * 1024 * 1024);
    // Only a model's write is let be so large.
    for (method, path) in [
        ("GET", format!("/api/models/{fingerprint}")),
        ("POST", "/api/models/sweep".to_string()),
        ("PUT", "/api/models/sweep".to_string()),
        ("PUT", format!("/api/models/{}", fingerprint.to_uppercase())),
        ("PUT", "/api/models".to_string()),
    ] {
        assert_eq!(Api::body_limit(method, &path), MAX_BODY, "{method} {path}");
    }

    let mut served = served();
    served.api.models_limit = 10;
    let (a, b, c) = (b"12345".as_slice(), b"67890".as_slice(), b"x".as_slice());
    let [fa, fb, fc] = [a, b, c].map(crate::store::token_of);
    assert_eq!(served.put_model(&fa, a).0, 200);
    assert_eq!(served.put_model(&fb, b).0, 200);
    let (status, answer) = served.put_model(&fc, c);
    assert_eq!((status, code(&answer)), (507, "models_full"), "{answer}");
    assert!(answer["error"]["message"]
        .as_str()
        .unwrap()
        .contains("10 bytes"));
    // One that is there takes no more room.
    assert_eq!(served.put_model(&fa, a).1["kept"], false);
    let mut order = vec![fa, fb];
    order.sort();
    assert_eq!(served.model_list(), order);
    assert_eq!(served.model_files(), 2);
}

#[test]
fn a_project_is_answered_with_the_models_it_names_that_are_not_kept() {
    let served = served();
    let (a, b) = (b"model a".as_slice(), b"model b".as_slice());
    let [fa, fb] = [a, b].map(crate::store::token_of);
    let put_project = |text: &str| {
        let response = served.send("PUT", "/api/projects/p-1", &[], text.as_bytes());
        let answer: Value = serde_json::from_slice(&response.body).unwrap();
        assert_eq!(response.status, 200, "{answer}");
        answer["lacking"].clone()
    };
    assert_eq!(
        put_project(&placing("p-1", &[&fa, &fb, &fa])),
        json!([fa, fb])
    );
    assert_eq!(served.put_model(&fb, b).0, 200);
    assert_eq!(put_project(&placing("p-1", &[&fa, &fb])), json!([fa]));
    assert_eq!(served.put_model(&fa, a).0, 200);
    assert_eq!(put_project(&placing("p-1", &[&fa, &fb])), json!([]));
    // A project that places none lacks none.
    assert_eq!(put_project(&placing("p-1", &[])), json!([]));
}

#[test]
fn a_sweep_moves_the_models_nothing_needs_to_the_backups() {
    let mut served = served();
    let names = ["placed", "kept", "loose"];
    let [placed, kept, loose] = names.map(|n| crate::store::token_of(n.as_bytes()));
    for name in names {
        let fingerprint = crate::store::token_of(name.as_bytes());
        assert_eq!(served.put_model(&fingerprint, name.as_bytes()).0, 200);
    }
    let text = placing("p-1", &[&placed]);
    let response = served.send("PUT", "/api/projects/p-1", &[], text.as_bytes());
    assert_eq!(response.status, 200);
    // Written a moment ago, none is a day old: a sweep that does not say when takes none.
    let (status, answer) = served.write("POST", "/api/models/sweep", json!({}));
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer, json!({ "ok": true, "removed": [] }));

    // Two days on, what is placed and what is to be kept stay.
    served.api.clock = || SystemTime::now() + Duration::from_secs(2 * 86_400);
    let (status, answer) = served.write(
        "POST",
        "/api/models/sweep",
        json!({ "keep": [kept, "not one"] }),
    );
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["removed"], json!([loose]));
    let mut left = vec![placed.clone(), kept.clone()];
    left.sort();
    assert_eq!(served.model_list(), left);
    let backups: Vec<String> = std::fs::read_dir(served._scratch.0.join("backups"))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.starts_with("model-"))
        .collect();
    assert_eq!(backups.len(), 1);
    assert!(
        backups[0].ends_with(&format!("-{loose}.step")),
        "{backups:?}"
    );
    // One that names a time, one that names nothing, and one with no body at all.
    let (_, answer) = served.write("POST", "/api/models/sweep", json!({ "before": 0 }));
    assert_eq!(answer["removed"], json!([]));
    let (_, answer) = served.write(
        "POST",
        "/api/models/sweep",
        json!({ "keep": null, "before": null }),
    );
    assert_eq!(answer["removed"], json!([kept]));
    assert_eq!(served.model_list(), [placed]);
    let response = served.send("POST", "/api/models/sweep", &[], b"");
    assert_eq!(response.status, 200);

    // What a sweep does not take.
    for body in [
        json!({ "keep": "x" }),
        json!({ "keep": [1] }),
        json!({ "before": "yesterday" }),
        json!({ "before": -1 }),
        json!({ "before": 1.5 }),
        json!({ "other": 1 }),
        json!([]),
    ] {
        let (status, answer) = served.write("POST", "/api/models/sweep", body.clone());
        assert_eq!((status, code(&answer)), (400, "bad_request"), "{body}");
    }
}

#[test]
fn a_sweep_takes_nothing_while_a_project_cannot_be_read() {
    let mut served = served();
    let loose = crate::store::token_of(b"loose");
    assert_eq!(served.put_model(&loose, b"loose").0, 200);
    let bad = served._scratch.0.join("projects").join("bad.json");
    std::fs::write(&bad, [0xff, 0xfe, b'{', 0, b'}', 0]).unwrap();
    served.api.clock = || SystemTime::now() + Duration::from_secs(2 * 86_400);
    let (status, answer) = served.write("POST", "/api/models/sweep", json!({}));
    assert_eq!((status, code(&answer)), (409, "unreadable"), "{answer}");
    assert_eq!(served.model_list(), [loose.as_str()]);
    std::fs::remove_file(&bad).unwrap();
    let (_, answer) = served.write("POST", "/api/models/sweep", json!({}));
    assert_eq!(answer["removed"], json!([loose]));
}

impl Served {
    /// What `POST /api/models/lacking` answers for these.
    fn lacking(&self, fingerprints: Value) -> (u16, Value) {
        self.write(
            "POST",
            "/api/models/lacking",
            json!({ "fingerprints": fingerprints }),
        )
    }

    /// The models a project's PUT says are lacking.
    fn lacking_of_project(&self, fingerprints: &[&str]) -> Value {
        let text = placing("p-1", fingerprints);
        let response = self.send("PUT", "/api/projects/p-1", &[], text.as_bytes());
        let answer: Value = serde_json::from_slice(&response.body).unwrap();
        assert_eq!(response.status, 200, "{answer}");
        answer["lacking"].clone()
    }
}

#[test]
fn a_model_whose_file_is_damaged_is_lacking_until_it_is_put_again() {
    let served = served();
    let (a, b) = (b"model a".as_slice(), b"model b".as_slice());
    let [fa, fb] = [a, b].map(crate::store::token_of);
    assert_eq!(served.put_model(&fa, a).0, 200);
    assert_eq!(served.put_model(&fb, b).0, 200);
    assert_eq!(served.lacking_of_project(&[&fa, &fb]), json!([]));
    // One emptied, one changed by hand.
    let models = served._scratch.0.join("models");
    std::fs::write(models.join(format!("{fa}.step")), b"").unwrap();
    std::fs::write(models.join(format!("{fb}.step")), b"changed by hand").unwrap();
    assert_eq!(served.lacking_of_project(&[&fa, &fb]), json!([fa, fb]));
    assert_eq!(
        served.lacking(json!([fb, fa])),
        (200, json!({ "lacking": [fb, fa] }))
    );
    // The list does not check: both files are there.
    assert_eq!(served.model_list().len(), 2);
    // Put again, each is written over and kept.
    for (f, bytes) in [(&fa, a), (&fb, b)] {
        let (status, answer) = served.put_model(f, bytes);
        assert_eq!(status, 200, "{answer}");
        assert_eq!(answer["kept"], true);
        assert_eq!(
            std::fs::read(models.join(format!("{f}.step"))).unwrap(),
            bytes
        );
    }
    assert_eq!(served.lacking_of_project(&[&fa, &fb]), json!([]));
    assert_eq!(served.lacking(json!([fa, fb])).1, json!({ "lacking": [] }));
}

#[test]
fn a_model_is_hashed_once_while_its_file_stays_as_it_is() {
    let served = served();
    let bytes = b"ISO-10303-21;".as_slice();
    let f = crate::store::token_of(bytes);
    assert_eq!(served.put_model(&f, bytes).0, 200);
    // Written here: known to be right without hashing it again.
    for _ in 0..3 {
        assert_eq!(served.lacking_of_project(&[&f]), json!([]));
        assert_eq!(served.lacking(json!([f])).1, json!({ "lacking": [] }));
        assert_eq!(served.put_model(&f, bytes).1["kept"], false);
    }
    assert_eq!(served.api.store.hashed(), 0);
    // Changed, it is hashed once more, and then not again.
    let path = served._scratch.0.join("models").join(format!("{f}.step"));
    std::fs::write(&path, b"changed").unwrap();
    for _ in 0..3 {
        assert_eq!(served.lacking(json!([f])).1, json!({ "lacking": [f] }));
    }
    assert_eq!(served.api.store.hashed(), 1);
}

#[test]
fn the_models_lacking_are_asked_for_by_fingerprint() {
    let served = served();
    let (a, b, c) = (b"a".as_slice(), b"b".as_slice(), b"c".as_slice());
    let [fa, fb, fc] = [a, b, c].map(crate::store::token_of);
    assert_eq!(served.put_model(&fb, b).0, 200);
    // In the order given, each once, fingerprints only.
    let (status, answer) = served.lacking(json!([fc, fb, "not one", fa.to_uppercase(), fa, fc]));
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer, json!({ "lacking": [fc, fa] }));
    assert_eq!(served.lacking(json!([])).1, json!({ "lacking": [] }));
    // What it does not take.
    for body in [
        json!({}),
        json!({ "fingerprints": null }),
        json!({ "fingerprints": fa }),
        json!({ "fingerprints": [fa, 7] }),
        json!({ "fingerprints": [], "other": 1 }),
    ] {
        let (status, answer) = served.write("POST", "/api/models/lacking", body.clone());
        assert_eq!((status, code(&answer)), (400, "bad_request"), "{body}");
    }
    // A write like any other, though it changes nothing.
    let body = json!({ "fingerprints": [fa] }).to_string();
    let send = |headers: &[(&str, &str)]| {
        let response = served.send("POST", "/api/models/lacking", headers, body.as_bytes());
        let answer: Value = serde_json::from_slice(&response.body).unwrap();
        (response.status, code(&answer).to_string())
    };
    assert_eq!(send(&[("x-inlay", "0")]), (403, "forbidden_origin".into()));
    assert_eq!(
        send(&[("origin", "https://elsewhere.example")]),
        (403, "forbidden_origin".into())
    );
    assert_eq!(send(&[OCTETS]), (415, "unsupported_media_type".into()));
    // Not a fingerprint: no other method has it, and it takes no query.
    assert_eq!(served.get("/api/models/lacking").0, 404);
    assert_eq!(served.put_model("lacking", b"x").0, 404);
    assert_eq!(
        served
            .send("DELETE", "/api/models/lacking", &[], b"")
            .status,
        404
    );
    let response = served.send("POST", "/api/models/lacking?all=1", &[], body.as_bytes());
    assert_eq!(response.status, 400);
}

#[test]
fn a_project_names_no_model_by_what_is_not_a_fingerprint() {
    let served = served();
    // The core refuses such a project, so `lacking` never holds one.
    let response = served.send(
        "PUT",
        "/api/projects/p-1",
        &[],
        placing("p-1", &["not one"]).as_bytes(),
    );
    assert_eq!(response.status, 422);
    let f = crate::store::token_of(b"f");
    assert_eq!(served.lacking_of_project(&[&f, &f.to_string()]), json!([f]));
}

#[test]
fn a_sweep_takes_nothing_written_in_the_last_day_whatever_before_it_names() {
    let served = served();
    let loose = crate::store::token_of(b"loose");
    assert_eq!(served.put_model(&loose, b"loose").0, 200);
    let now = millis(SystemTime::now());
    for before in [now - 1_000, now + 86_400_000, u64::MAX] {
        let (status, answer) =
            served.write("POST", "/api/models/sweep", json!({ "before": before }));
        assert_eq!(status, 200, "{answer}");
        assert_eq!(answer["removed"], json!([]), "{before}");
    }
    assert_eq!(served.model_list(), [loose.as_str()]);
}

#[test]
fn a_folder_in_a_models_place_is_said_in_the_servers_own_words() {
    let served = served();
    let f = crate::store::token_of(b"x");
    std::fs::create_dir(served._scratch.0.join("models").join(format!("{f}.step"))).unwrap();
    let (status, answer) = served.put_model(&f, b"x");
    assert_eq!((status, code(&answer)), (409, "unreadable"), "{answer}");
    let message = answer["error"]["message"].as_str().unwrap();
    assert!(message.contains("not a file"), "{message}");
    assert!(!message.to_lowercase().contains("os error"), "{message}");
    assert_eq!(served.lacking(json!([f])).1, json!({ "lacking": [f] }));
}

#[test]
fn a_method_a_model_path_does_not_have_is_told_before_its_content_type() {
    let served = served();
    let f = crate::store::token_of(b"x");
    let one = format!("/api/models/{f}");
    for (method, path) in [
        ("POST", one.as_str()),
        ("PATCH", one.as_str()),
        ("DELETE", one.as_str()),
        ("HEAD", one.as_str()),
        ("PUT", "/api/models"),
        ("POST", "/api/models"),
        ("DELETE", "/api/models"),
    ] {
        for headers in [
            &[OCTETS][..],
            &[("content-type", "application/json")][..],
            &[("content-type", "")][..],
            &[("content-type", "text/plain"), ("x-inlay", "")][..],
        ] {
            let response = served.send(method, path, headers, b"x");
            let answer: Value = serde_json::from_slice(&response.body).unwrap();
            assert_eq!(
                (response.status, code(&answer)),
                (405, "method_not_allowed"),
                "{method} {path} {headers:?}"
            );
        }
    }
    assert_eq!(served.model_files(), 0);
}

#[test]
fn each_write_is_sent_as_its_own_type() {
    let served = served();
    let f = crate::store::token_of(b"x");
    let text = placing("p-1", &[]);
    let response = served.send("PUT", "/api/projects/p-1", &[OCTETS], text.as_bytes());
    let answer: Value = serde_json::from_slice(&response.body).unwrap();
    assert_eq!(
        (response.status, code(&answer)),
        (415, "unsupported_media_type")
    );
    let response = served.send(
        "PUT",
        &format!("/api/models/{f}"),
        &[("content-type", "application/json")],
        b"x",
    );
    let answer: Value = serde_json::from_slice(&response.body).unwrap();
    assert_eq!(
        (response.status, code(&answer)),
        (415, "unsupported_media_type")
    );
    assert!(served.get("/api/projects").1["projects"]
        .as_array()
        .unwrap()
        .is_empty());
    assert_eq!(served.model_files(), 0);
}
