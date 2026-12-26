// SPDX-License-Identifier: GPL-3.0-or-later
//! FOR-01/02, UC7. Local reports in JSON, CSV and PDF. No file content is ever included.
use crate::{db, ExportRecord, Item, Job, Result, Store};
use recovery_core::journal::{mask, now_utc};
use rusqlite::params;
use serde::Serialize;
use sha2::{Digest, Sha256};

/// Beyond this a report stops being readable; the totals stay exact.
const MAX_ROWS: usize = 100_000;

pub const REMINDERS: [&str; 3] = [
    "Utilisez un bloqueur d'écriture matériel pour toute démarche probatoire.",
    "Ce rapport est une preuve technique locale. Ce n'est pas un certificat et il ne garantit pas la recevabilité devant un tribunal.",
    "L'utilisateur doit disposer de l'accord du propriétaire du support.",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Json,
    Csv,
    Pdf,
}

impl Format {
    pub fn parse(s: &str) -> Result<Self> {
        match s {
            "json" => Ok(Self::Json),
            "csv" => Ok(Self::Csv),
            "pdf" => Ok(Self::Pdf),
            _ => Err("REPORT_FORMAT"),
        }
    }
    pub fn extension(self) -> &'static str {
        match self {
            Self::Json => "json",
            Self::Csv => "csv",
            Self::Pdf => "pdf",
        }
    }
}

#[derive(Serialize)]
struct Event {
    utc: String,
    code: String,
}

#[derive(Serialize)]
struct Report {
    tool: &'static str,
    version: &'static str,
    operator: String,
    generated_utc: String,
    session: i64,
    method: String,
    state: String,
    complete: bool,
    source_bytes: u64,
    source_fingerprint: String,
    total_candidates: u64,
    listed_candidates: usize,
    paths_masked: bool,
    events: Vec<Event>,
    exports: Vec<ExportRecord>,
    candidates: Vec<Item>,
    reminders: [&'static str; 3],
}

/// Spreadsheet programs execute cells starting with these characters.
fn cell(value: &str) -> String {
    let guard = if value.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        "'"
    } else {
        ""
    };
    format!("\"{guard}{}\"", value.replace('"', "\"\""))
}

fn csv(r: &Report) -> Vec<u8> {
    let mut out = String::from("\u{feff}section;name;size;status;reason;deleted;offset;sha256\r\n");
    let mut row = |fields: [&str; 8]| {
        out.push_str(&fields.map(cell).join(";"));
        out.push_str("\r\n");
    };
    let summary = [
        ("tool", format!("{} {}", r.tool, r.version)),
        ("operator", r.operator.clone()),
        ("generated_utc", r.generated_utc.clone()),
        ("method", r.method.clone()),
        ("state", r.state.clone()),
        ("source_fingerprint", r.source_fingerprint.clone()),
        ("total_candidates", r.total_candidates.to_string()),
    ];
    for (key, value) in &summary {
        row(["summary", key, "", value, "", "", "", ""]);
    }
    for e in &r.events {
        row(["event", &e.code, "", &e.utc, "", "", "", ""]);
    }
    for c in &r.candidates {
        row([
            "candidate",
            &c.name,
            &c.size.to_string(),
            &c.status,
            &c.reason,
            &c.deleted.to_string(),
            &c.offset.map_or(String::new(), |o| o.to_string()),
            c.sha256.as_deref().unwrap_or(""),
        ]);
    }
    for e in &r.exports {
        row([
            "export",
            &e.name,
            &e.bytes.to_string(),
            e.error.as_deref().unwrap_or("verified_copy"),
            "",
            "",
            "",
            e.sha256.as_deref().unwrap_or(""),
        ]);
    }
    for reminder in r.reminders {
        row(["reminder", reminder, "", "", "", "", "", ""]);
    }
    out.into_bytes()
}

fn lines(r: &Report) -> Vec<String> {
    let mut out = vec![
        "Monthe Recovery - Rapport de session".into(),
        String::new(),
        format!("Version : {}", r.version),
        format!("Opérateur : {}", r.operator),
        format!("Généré (UTC) : {}", r.generated_utc),
        format!(
            "Session {} - méthode {} - état {}",
            r.session, r.method, r.state
        ),
    ];
    if !r.complete {
        out.push("ATTENTION : session incomplète.".into());
    }
    out.push(format!("Taille de la source : {} octets", r.source_bytes));
    out.push(format!("Empreinte source : {}", r.source_fingerprint));
    out.push(format!(
        "Candidats : {} (listés : {})",
        r.total_candidates, r.listed_candidates
    ));
    out.push(String::new());
    out.push("Journal".into());
    out.extend(r.events.iter().map(|e| format!("  {}  {}", e.utc, e.code)));
    out.push(String::new());
    out.push("Exports".into());
    for e in &r.exports {
        out.push(format!("  {} - {} octets", e.name, e.bytes));
        out.push(format!(
            "    {}",
            e.sha256.as_deref().or(e.error.as_deref()).unwrap_or("-")
        ));
    }
    out.push(String::new());
    out.push("Candidats".into());
    for c in &r.candidates {
        out.push(format!(
            "  {} - {} octets - {} ({})",
            c.name, c.size, c.status, c.reason
        ));
    }
    out.push(String::new());
    out.extend(r.reminders.iter().map(|s| s.to_string()));
    out
}

/// Encode one line for the WinAnsi Helvetica font; unsupported characters become '?'.
fn pdf_text(line: &str) -> Vec<u8> {
    let mut out = vec![b'('];
    for c in line.chars() {
        match c {
            '(' | ')' | '\\' => out.extend([b'\\', c as u8]),
            ' '..='~' | '\u{a0}'..='\u{ff}' => out.push(c as u8),
            '’' => out.push(0x92),
            _ => out.push(b'?'),
        }
    }
    out.extend(b") Tj T*\n");
    out
}

/// Minimal single-font PDF 1.4: A4 pages, 60 lines each, long lines wrapped.
fn pdf(lines: &[String]) -> Vec<u8> {
    let wrapped: Vec<String> = lines
        .iter()
        .flat_map(|l| {
            let chars: Vec<char> = l.chars().collect();
            if chars.is_empty() {
                vec![String::new()]
            } else {
                chars.chunks(95).map(|c| c.iter().collect()).collect()
            }
        })
        .collect();
    let pages: Vec<&[String]> = wrapped.chunks(60).collect();
    let mut objects: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        Vec::new(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
            .to_vec(),
    ];
    let mut kids = String::new();
    for page in pages {
        let mut stream = b"BT /F1 9 Tf 12 TL 50 800 Td\n".to_vec();
        for line in page {
            stream.extend(pdf_text(line));
        }
        stream.extend(b"ET");
        let id = objects.len() + 1;
        kids.push_str(&format!("{id} 0 R "));
        objects.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 3 0 R >> >> /Contents {} 0 R >>", id + 1).into_bytes());
        let mut content = format!("<< /Length {} >>\nstream\n", stream.len()).into_bytes();
        content.extend(stream);
        content.extend(b"\nendstream");
        objects.push(content);
    }
    let count = (objects.len() - 3) / 2;
    objects[1] = format!("<< /Type /Pages /Kids [{kids}] /Count {count} >>").into_bytes();
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (i, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend(format!("{} 0 obj\n", i + 1).into_bytes());
        out.extend(body);
        out.extend(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).into_bytes());
    for offset in offsets {
        out.extend(format!("{offset:010} 00000 n \n").into_bytes());
    }
    out.extend(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .into_bytes(),
    );
    out
}

impl Store {
    /// Render a session report and record its digest.
    pub fn report(
        &self,
        id: i64,
        format: Format,
        operator: &str,
        mask_paths: bool,
    ) -> Result<Vec<u8>> {
        let job: Job = self
            .jobs()?
            .into_iter()
            .find(|j| j.id == id)
            .ok_or("UNKNOWN_JOB")?;
        let operator: String = operator
            .chars()
            .filter(|c| !c.is_control())
            .take(120)
            .collect();
        if operator.trim().is_empty() {
            return Err("OPERATOR_REQUIRED");
        }
        let mut candidates = Vec::new();
        let mut after = 0;
        while candidates.len() < MAX_ROWS {
            let page = self.page(id, after, "", "", 500)?;
            let Some(last) = page.last() else { break };
            after = last.id;
            candidates.extend(page);
        }
        let mut exports = self.exports(id)?;
        if mask_paths {
            for c in &mut candidates {
                c.name = mask(&c.name);
            }
            for e in &mut exports {
                e.name = mask(&e.name);
            }
        }
        let mut query = self
            .0
            .prepare("SELECT timestamp,code FROM events WHERE job_id=? ORDER BY id")
            .map_err(db)?;
        let events = query
            .query_map([id], |r| {
                Ok(Event {
                    utc: r.get(0)?,
                    code: r.get(1)?,
                })
            })
            .map_err(db)?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(db)?;
        let report = Report {
            tool: "Monthe Recovery",
            version: env!("CARGO_PKG_VERSION"),
            operator,
            generated_utc: now_utc(),
            session: id,
            complete: job.state == "done",
            method: job.mode,
            state: job.state,
            source_bytes: job.size,
            source_fingerprint: job.fingerprint,
            total_candidates: job.count,
            listed_candidates: candidates.len(),
            paths_masked: mask_paths,
            events,
            exports,
            candidates,
            reminders: REMINDERS,
        };
        let bytes = match format {
            Format::Json => serde_json::to_vec_pretty(&report).map_err(|_| "REPORT_FORMAT")?,
            Format::Csv => csv(&report),
            Format::Pdf => pdf(&lines(&report)),
        };
        self.0
            .execute(
                "INSERT INTO reports(job_id,digest) VALUES (?,?)",
                params![id, format!("{:x}", Sha256::digest(&bytes))],
            )
            .map_err(db)?;
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spreadsheet_formulas_are_neutralised() {
        assert_eq!(cell("=HYPERLINK(\"x\")"), "\"'=HYPERLINK(\"\"x\"\")\"");
        assert_eq!(cell("photo.jpg"), "\"photo.jpg\"");
    }

    #[test]
    fn pdf_has_a_consistent_cross_reference_table() {
        let text: Vec<String> = (0..130).map(|i| format!("é ligne ({i}) \\")).collect();
        let bytes = pdf(&text);
        let find = |n: &[u8]| bytes.windows(n.len()).position(|w| w == n).unwrap();
        let xref = find(b"xref\n0 ");
        let tail = String::from_utf8_lossy(&bytes[bytes.len() - 40..]).into_owned();
        assert!(tail.contains(&format!("startxref\n{xref}\n%%EOF")));
        assert!(bytes.windows(8).any(|w| w == b"/Count 3"));
    }
}
