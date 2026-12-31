// SPDX-License-Identifier: GPL-3.0-or-later
//! Donations and support requests, sent to the official portal only when the person
//! asks. No credential is held here: the portal talks to its own providers.
use crate::Result;
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};
use std::{io::Read, path::Path, time::Duration};

const API: &str = "https://monthenetwork.com/api/v1";
const APP: &str = "montherecovery";
/// The only domain a checkout page may live on, as documented by the portal's server
/// (`trustedCheckout`). A security allowlist: never shown to the person.
const CHECKOUT_DOMAIN: &str = "geniuspay.ci";
const UNAVAILABLE: &str = "PORTAL_UNAVAILABLE";
const INVALID: &str = "PORTAL_REFUSED";
const CATEGORIES: [&str; 8] = [
    "general", "install", "update", "bug", "payment", "feature", "security", "info",
];

fn uuid(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => b == b'-',
            14 => b == b'4',
            19 => matches!(b, b'8' | b'9' | b'a' | b'b'),
            _ => matches!(b, b'0'..=b'9' | b'a'..=b'f'),
        })
}
fn currency(country: &str) -> Option<&'static str> {
    match country {
        "CM" | "GA" | "CG" | "TD" | "CF" | "GQ" => Some("XAF"),
        "CI" | "SN" | "BF" | "ML" | "BJ" | "TG" => Some("XOF"),
        "FR" | "BE" | "DE" | "IT" | "ES" | "LU" => Some("EUR"),
        _ => None,
    }
}
/// Length as the portal counts it.
fn length(text: &str) -> usize {
    text.encode_utf16().count()
}
fn email(address: &str) -> bool {
    length(address) <= 254
        && !address.chars().any(|c| c.is_whitespace() || c.is_control())
        && address.split_once('@').is_some_and(|(local, domain)| {
            !local.is_empty()
                && !domain.contains('@')
                && domain.contains('.')
                && !domain.starts_with('.')
                && !domain.ends_with('.')
        })
}

/// HTTPS on the documented domain, without user, password or port.
pub(crate) fn trusted_checkout(url: &str) -> bool {
    if url.len() > 2048
        || !url
            .bytes()
            .all(|b| b.is_ascii_graphic() && !matches!(b, b'"' | b'\\' | b'<' | b'>'))
    {
        return false;
    }
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    host.bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
        && (host == CHECKOUT_DOMAIN
            || host
                .strip_suffix(CHECKOUT_DOMAIN)
                .is_some_and(|sub| sub.len() > 1 && sub.ends_with('.')))
}

#[derive(Debug)]
pub(crate) struct Donation {
    pub id: String,
    pub amount: u64,
    pub country: String,
    pub email: Option<String>,
    pub locale: String,
}
impl Donation {
    fn body(&self) -> Result<Value> {
        let currency = currency(&self.country).ok_or(INVALID)?;
        let range = if currency == "EUR" {
            1..=750
        } else {
            200..=500_000
        };
        if !range.contains(&self.amount) {
            return Err("DONATION_AMOUNT");
        }
        if !uuid(&self.id) || !matches!(self.locale.as_str(), "fr" | "en") {
            return Err(INVALID);
        }
        let mut body = json!({"id":self.id,"app":APP,"montant":self.amount,"pays":self.country,"locale":self.locale});
        if let Some(address) = self.email.as_deref().filter(|a| !a.is_empty()) {
            if !email(address) {
                return Err(INVALID);
            }
            body["email"] = json!(address);
        }
        Ok(body)
    }
}

/// Portal limits for the files of one request.
const MAX_FILES: usize = 2;
const MAX_ATTACHED: u64 = 2 * 1024 * 1024;

/// A file the person picked, read once so that what was listed is what is sent.
#[derive(Clone)]
pub(crate) struct Attachment {
    pub id: u64,
    pub name: String,
    kind: &'static str,
    data: Vec<u8>,
}
impl Attachment {
    pub(crate) fn listed(&self) -> Value {
        json!({"id":self.id,"name":self.name,"size":self.data.len()})
    }
}

fn plain(text: &str) -> bool {
    !text
        .chars()
        .any(|c| matches!(c, '\0'..='\x08' | '\x0b' | '\x0e'..='\x1f' | '\x7f'))
}

/// The accepted type, when the extension and the content agree.
fn kind(name: &str, data: &[u8]) -> Option<&'static str> {
    let extension = name.rsplit_once('.')?.1.to_ascii_lowercase();
    match extension.as_str() {
        "png" if data.starts_with(b"\x89PNG\r\n\x1a\n") => Some("image/png"),
        "jpg" | "jpeg" if data.starts_with(&[0xff, 0xd8, 0xff]) => Some("image/jpeg"),
        "pdf" if data.starts_with(b"%PDF-") => Some("application/pdf"),
        // Text as the portal accepts it: UTF-8 without control characters.
        "txt" | "log" if std::str::from_utf8(data).is_ok_and(plain) => Some("text/plain"),
        _ => None,
    }
}

/// Reads a picked file, within what the files already listed leave free.
pub(crate) fn attach(id: u64, path: &Path, listed: &[Attachment]) -> Result<Attachment> {
    if listed.len() >= MAX_FILES {
        return Err("ATTACHMENT_COUNT");
    }
    let room = MAX_ATTACHED - listed.iter().map(|a| a.data.len() as u64).sum::<u64>();
    // The name only: the folders it came from are never sent.
    let full = path.file_name().ok_or("INVALID_PATH")?.to_string_lossy();
    let mut name: Vec<char> = full.chars().filter(|c| !c.is_control()).collect();
    if name.len() > 100 {
        name.drain(..name.len() - 100);
    }
    let name: String = name.into_iter().collect();
    let file = std::fs::File::open(path).map_err(|_| "INVALID_PATH")?;
    if !file.metadata().map_err(|_| "INVALID_PATH")?.is_file() {
        return Err("INVALID_PATH");
    }
    let mut data = Vec::new();
    file.take(room + 1)
        .read_to_end(&mut data)
        .map_err(|_| "INVALID_PATH")?;
    if data.len() as u64 > room {
        return Err("ATTACHMENT_TOO_LARGE");
    }
    let kind = kind(&name, &data)
        .filter(|_| !data.is_empty())
        .ok_or("ATTACHMENT_TYPE")?;
    Ok(Attachment {
        id,
        name,
        kind,
        data,
    })
}

pub(crate) struct Ticket {
    pub id: String,
    pub category: String,
    pub email: String,
    pub name: Option<String>,
    pub subject: String,
    pub message: String,
    pub diagnostics: Option<String>,
    pub locale: String,
    pub attachments: Vec<Attachment>,
}
impl Ticket {
    fn body(&self) -> Result<Value> {
        let subject = self.subject.trim();
        let message = self.message.trim();
        let name = self
            .name
            .as_deref()
            .map(str::trim)
            .filter(|n| !n.is_empty());
        let diagnostics = self.diagnostics.as_deref().filter(|d| !d.is_empty());
        if !uuid(&self.id)
            || !CATEGORIES.contains(&self.category.as_str())
            || !matches!(self.locale.as_str(), "fr" | "en")
            || !email(&self.email)
            || !(3..=150).contains(&length(subject))
            || !(10..=5000).contains(&length(message))
            || name.is_some_and(|n| length(n) > 80)
            || diagnostics.is_some_and(|d| length(d) > 4000)
        {
            return Err(INVALID);
        }
        let mut body = json!({"id":self.id,"app":APP,"category":self.category,"email":self.email,
            "subject":subject,"message":message,"version":env!("CARGO_PKG_VERSION"),
            "os":if cfg!(windows) { "windows" } else { "linux" },"locale":self.locale});
        if let Some(name) = name {
            body["name"] = json!(name);
        }
        if let Some(text) = diagnostics {
            body["diagnostics"] = json!(text);
        }
        if !self.attachments.is_empty() {
            let total: usize = self.attachments.iter().map(|a| a.data.len()).sum();
            if self.attachments.len() > MAX_FILES || total as u64 > MAX_ATTACHED {
                return Err("ATTACHMENT_TOO_LARGE");
            }
            body["attachments"] = self
                .attachments
                .iter()
                .map(|a| json!({"name":a.name,"type":a.kind,"data":STANDARD.encode(&a.data)}))
                .collect();
        }
        Ok(body)
    }
}

/// The text the person reads, and may attach to a request. Only the application's own
/// facts and error codes: no file name, path, drive or recovered content.
pub(crate) fn diagnostics(locale: &str, errors: &[&str]) -> String {
    format!(
        "Monthe Recovery {}\nSystem: {} {}\nLanguage: {}\nError codes of this session: {}",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH,
        if locale == "en" { "en" } else { "fr" },
        if errors.is_empty() {
            "none".to_owned()
        } else {
            errors.join(", ")
        }
    )
}

fn refusal(status: u16, body: &[u8]) -> &'static str {
    let code = serde_json::from_slice::<Value>(body)
        .ok()
        .and_then(|v| {
            v.get("error")
                .or_else(|| v.get("erreur"))
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
        .unwrap_or_default();
    match (status, code.as_str()) {
        (429, _) => "PORTAL_BUSY",
        (503, _) | (404, "" | "NOT_FOUND") => "PORTAL_CLOSED",
        (409, _) => "DONATION_EXPIRED",
        (_, "INVALID_AMOUNT") => "DONATION_AMOUNT",
        (_, "invalid_attachment") => "ATTACHMENT_REFUSED",
        (413, _) | (_, "too_large") => "ATTACHMENT_TOO_LARGE",
        (400..=499, _) => INVALID,
        _ => UNAVAILABLE,
    }
}

/// One request, no redirect, small answer.
fn call(path: &str, body: Option<&Value>) -> Result<Value> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .https_only(true)
        .max_redirects(0)
        .http_status_as_error(false)
        // Attached files make a request larger and slower to send.
        .timeout_global(Some(Duration::from_secs(120)))
        .user_agent("Monthe-Recovery")
        .build()
        .into();
    let url = format!("{API}{path}");
    let answer = match body {
        Some(body) => agent
            .post(&url)
            .header("Content-Type", "application/json")
            .send(body.to_string().as_str()),
        None => agent.get(&url).call(),
    }
    .map_err(|_| UNAVAILABLE)?;
    let status = answer.status().as_u16();
    let mut bytes = Vec::new();
    answer
        .into_body()
        .into_reader()
        .take(65_536)
        .read_to_end(&mut bytes)
        .map_err(|_| UNAVAILABLE)?;
    if !matches!(status, 200 | 201) {
        return Err(refusal(status, &bytes));
    }
    serde_json::from_slice(&bytes).map_err(|_| UNAVAILABLE)
}

/// What the interface learns of a donation: never an address.
fn donation_state(id: &str, answer: &Value) -> Result<Value> {
    if answer.get("id").and_then(Value::as_str) != Some(id)
        || answer.get("app").and_then(Value::as_str) != Some(APP)
    {
        return Err(UNAVAILABLE);
    }
    let state = answer
        .get("etat")
        .and_then(Value::as_str)
        .ok_or(UNAVAILABLE)?;
    Ok(json!({"state":state,"amount":answer.get("montant"),"currency":answer.get("devise")}))
}

/// Creates the donation, or finds it again with the same id, and gives the checkout
/// page to `open`. Opening that page is not a payment: only `status` says what happened.
pub(crate) fn donate(donation: &Donation, open: impl FnOnce(&str) -> Result<()>) -> Result<Value> {
    let answer = call("/dons", Some(&donation.body()?))?;
    let mut state = donation_state(&donation.id, &answer)?;
    if let Some(url) = answer.get("lien").and_then(Value::as_str) {
        if !trusted_checkout(url) {
            return Err("CHECKOUT_UNTRUSTED");
        }
        open(url)?;
        state["opened"] = json!(true);
    }
    Ok(state)
}

pub(crate) fn status(id: &str) -> Result<Value> {
    if !uuid(id) {
        return Err(INVALID);
    }
    donation_state(id, &call(&format!("/dons/{id}"), None)?)
}

pub(crate) fn send(ticket: &Ticket) -> Result<Value> {
    let answer = call("/support/tickets", Some(&ticket.body()?))?;
    let reference = answer
        .get("reference")
        .and_then(Value::as_str)
        .filter(|r| !r.is_empty() && r.len() <= 80)
        .ok_or(UNAVAILABLE)?;
    Ok(json!({"reference":reference,"status":answer.get("status")}))
}

#[cfg(test)]
mod tests {
    use super::*;
    const ID: &str = "0f8fad5b-d9cb-469f-a165-70867728950e";

    #[test]
    fn only_the_documented_https_domain_opens() {
        for good in [
            "https://geniuspay.ci/checkout/abc?x=1&y=2",
            "https://pay.geniuspay.ci/c/1",
        ] {
            assert!(trusted_checkout(good), "{good}");
        }
        for bad in [
            "http://pay.geniuspay.ci/c",
            "https://geniuspay.ci.example.org/c",
            "https://evilgeniuspay.ci/c",
            "https://.geniuspay.ci/c",
            "https://user@geniuspay.ci/c",
            "https://geniuspay.ci:444/c",
            "https://example.org/?https://geniuspay.ci",
            "https://geniuspay.ci/a b",
            "https://geniuspay.ci\\@example.org",
            "file:///c:/windows/system32/calc.exe",
        ] {
            assert!(!trusted_checkout(bad), "{bad}");
        }
    }

    #[test]
    fn a_donation_is_checked_before_it_leaves() {
        let mut d = Donation {
            id: ID.into(),
            amount: 1000,
            country: "CM".into(),
            email: None,
            locale: "fr".into(),
        };
        let body = d.body().unwrap();
        assert_eq!(body["app"], "montherecovery");
        assert_eq!(body["montant"], 1000);
        assert!(body.get("email").is_none());
        d.amount = 100;
        assert_eq!(d.body().unwrap_err(), "DONATION_AMOUNT");
        d.country = "FR".into();
        d.amount = 5;
        d.email = Some("a@example.org".into());
        assert_eq!(d.body().unwrap()["email"], "a@example.org");
        d.email = Some("not an address".into());
        assert_eq!(d.body().unwrap_err(), INVALID);
        d.email = None;
        d.id = "1".into();
        assert_eq!(d.body().unwrap_err(), INVALID);
    }

    #[test]
    fn a_ticket_carries_only_what_was_typed() {
        let mut t = Ticket {
            id: ID.into(),
            category: "bug".into(),
            email: "a@example.org".into(),
            name: Some("  ".into()),
            subject: "Scan".into(),
            message: "The scan stops early.".into(),
            diagnostics: None,
            locale: "en".into(),
            attachments: vec![],
        };
        let body = t.body().unwrap();
        assert!(body.get("name").is_none() && body.get("diagnostics").is_none());
        // The portal refuses unknown fields: nothing is added without a file.
        assert!(body.get("attachments").is_none());
        assert_eq!(body["version"], env!("CARGO_PKG_VERSION"));
        t.message = "short".into();
        assert_eq!(t.body().unwrap_err(), INVALID);
        t.message = "x".repeat(5001);
        assert_eq!(t.body().unwrap_err(), INVALID);
    }

    #[test]
    fn only_small_files_of_the_accepted_types_are_attached() {
        let folder = tempfile::tempdir().unwrap();
        let file = |name: &str, data: &[u8]| {
            let path = folder.path().join(name);
            std::fs::write(&path, data).unwrap();
            path
        };
        let log = attach(1, &file("error.log", b"code DEVICE_BUSY"), &[]).unwrap();
        assert_eq!((log.name.as_str(), log.kind), ("error.log", "text/plain"));
        let shot = file("shot.PNG", b"\x89PNG\r\n\x1a\nrest");
        let shot = attach(2, &shot, std::slice::from_ref(&log)).unwrap();
        assert_eq!(shot.kind, "image/png");
        let third = file("third.txt", b"x");
        assert_eq!(
            attach(3, &third, &[log.clone(), shot]).err(),
            Some("ATTACHMENT_COUNT")
        );
        for (name, data) in [
            ("program.exe", &b"MZ"[..]),
            ("fake.png", b"MZ"),
            ("binary.txt", b"a\0b"),
            ("colours.log", b"\x1b[31mred"),
            ("empty.txt", b""),
        ] {
            assert_eq!(
                attach(4, &file(name, data), &[]).err(),
                Some("ATTACHMENT_TYPE"),
                "{name}"
            );
        }
        let half = file("half.txt", &vec![b'a'; MAX_ATTACHED as usize / 2 + 1]);
        let first = attach(5, &half, &[]).unwrap();
        assert_eq!(
            attach(6, &half, std::slice::from_ref(&first)).err(),
            Some("ATTACHMENT_TOO_LARGE")
        );
        assert_eq!(
            refusal(400, br#"{"error":"invalid_attachment"}"#),
            "ATTACHMENT_REFUSED"
        );
        assert_eq!(
            refusal(400, br#"{"error":"too_large"}"#),
            "ATTACHMENT_TOO_LARGE"
        );
    }

    #[test]
    fn answers_are_reduced_and_refusals_are_named() {
        let answer = json!({"id":ID,"app":APP,"etat":"en_cours","montant":500,"devise":"XAF",
            "lien":"https://example.org"});
        let state = donation_state(ID, &answer).unwrap();
        assert_eq!(state["state"], "en_cours");
        assert!(state.get("lien").is_none());
        assert!(donation_state("other", &answer).is_err());
        assert_eq!(refusal(429, b""), "PORTAL_BUSY");
        assert_eq!(refusal(503, br#"{"error":"X"}"#), "PORTAL_CLOSED");
        assert_eq!(
            refusal(422, br#"{"erreur":"INVALID_AMOUNT"}"#),
            "DONATION_AMOUNT"
        );
        assert_eq!(refusal(400, br#"{"error":"X"}"#), INVALID);
        assert_eq!(refusal(502, b"<html>"), UNAVAILABLE);
        let text = diagnostics("fr", &["DEVICE_BUSY"]);
        assert!(text.contains("DEVICE_BUSY") && !text.contains(['\\', '/']));
    }
}
