// SPDX-License-Identifier: GPL-3.0-or-later
//! D3 p. 15: replay, expiry, wrong phrase, unknown version — on disposable images only.
use privileged_helper::{image::Images, Session};
use serde_json::{json, Value};
use std::{
    cell::Cell,
    path::Path,
    rc::Rc,
    time::{Duration, Instant},
};

fn image(dir: &Path) -> String {
    let path = dir.join("LABO.img");
    std::fs::write(&path, vec![0x5A; 2 << 20]).unwrap();
    path.to_str().unwrap().to_owned()
}
fn send(s: &mut Session<Images>, cmd: &str, params: Value) -> Value {
    let line = json!({"v":1,"id":1,"cmd":cmd,"params":params}).to_string();
    s.handle(&line, &mut |_, _| true)
}
/// Plan then confirm, returning the token.
fn confirmed(s: &mut Session<Images>, path: &str) -> String {
    let plan = send(s, "request_erase_plan", json!({"target":path}));
    let data = &plan["data"];
    let answer = send(
        s,
        "confirm_erase_plan",
        json!({"plan_id":data["plan_id"],"phrase":data["phrase"]}),
    );
    answer["data"]["token"].as_str().unwrap().to_owned()
}
fn untouched(path: &str) -> bool {
    std::fs::read(path).unwrap().iter().all(|b| *b == 0x5A)
}

#[test]
fn a_token_works_once_and_erases_the_synthetic_image() {
    let dir = tempfile::tempdir().unwrap();
    let path = image(dir.path());
    let mut s = Session::new(Images { allow_writes: true });
    let token = confirmed(&mut s, &path);
    let out = send(&mut s, "execute", json!({"token":token}));
    assert_eq!(out["data"]["status"], "verified_success", "{out}");
    assert!(std::fs::read(&path).unwrap().iter().all(|b| *b == 0));
    let replay = send(&mut s, "execute", json!({"token":token}));
    assert_eq!(replay["error"]["code"], "UNKNOWN_PLAN");
}

#[test]
fn simulation_is_the_default_and_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let path = image(dir.path());
    let mut s = Session::new(Images {
        allow_writes: false,
    });
    let token = confirmed(&mut s, &path);
    let out = send(&mut s, "execute", json!({"token":token}));
    assert_eq!(out["data"]["simulation"], true);
    assert!(untouched(&path));
}

#[test]
fn bad_phrase_bad_token_expiry_and_substitution_write_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let path = image(dir.path());
    let now = Rc::new(Cell::new(Instant::now()));
    let clock = now.clone();
    let mut s = Session::with_clock(Images { allow_writes: true }, Box::new(move || clock.get()));

    let plan = send(&mut s, "request_erase_plan", json!({"target":path}));
    let id = plan["data"]["plan_id"].clone();
    let wrong = send(
        &mut s,
        "confirm_erase_plan",
        json!({"plan_id":id,"phrase":"effacer"}),
    );
    assert_eq!(wrong["error"]["code"], "PHRASE_MISMATCH");

    confirmed(&mut s, &path);
    let forged = send(&mut s, "execute", json!({"token":"0"}));
    assert_eq!(forged["error"]["code"], "BAD_TOKEN");

    let token = confirmed(&mut s, &path);
    now.set(now.get() + Duration::from_secs(121));
    let late = send(&mut s, "execute", json!({"token":token}));
    assert_eq!(late["error"]["code"], "TOKEN_EXPIRED");
    assert!(untouched(&path));

    // The medium is swapped between confirmation and execution (T05).
    let token = confirmed(&mut s, &path);
    std::fs::write(&path, vec![0x5A; 3 << 20]).unwrap();
    let swapped = send(&mut s, "execute", json!({"token":token}));
    assert_eq!(swapped["data"]["detail"], "IDENTITY_CHANGED", "{swapped}");
    assert_eq!(swapped["data"]["written"], 0);
    assert!(untouched(&path));
}

#[test]
fn malformed_messages_are_refused() {
    let mut s = Session::new(Images {
        allow_writes: false,
    });
    for (line, code) in [
        (
            r#"{"v":2,"id":1,"cmd":"execute","params":{"token":""}}"#.to_owned(),
            "VERSION",
        ),
        (
            r#"{"v":1,"id":1,"cmd":"format","params":{}}"#.to_owned(),
            "BAD_REQUEST",
        ),
        ("x".repeat(5000), "MESSAGE_TOO_LARGE"),
    ] {
        assert_eq!(s.handle(&line, &mut |_, _| true)["error"]["code"], code);
    }
}

#[test]
fn format_confirmation_is_single_use_and_never_writes() {
    let dir = tempfile::tempdir().unwrap();
    let path = image(dir.path());
    let mut session = Session::new(Images {
        allow_writes: false,
    });
    let plan = send(
        &mut session,
        "format",
        json!({"target":path,"filesystem":"fat32","label":"LAB"}),
    );
    assert_eq!(plan["data"]["phrase"], "FORMATER LAB", "{plan}");
    let reply = send(
        &mut session,
        "confirm_format",
        json!({"plan_id":plan["data"]["plan_id"],"phrase":"FORMATER LAB"}),
    );
    let args = json!({"token":reply["data"]["token"]});
    assert_eq!(
        send(&mut session, "execute", args.clone())["data"]["bytes_written"],
        0
    );
    assert_eq!(
        send(&mut session, "execute", args)["error"]["code"],
        "UNKNOWN_PLAN"
    );
    assert!(untouched(&path));
}
