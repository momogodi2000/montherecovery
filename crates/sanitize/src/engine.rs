// SPDX-License-Identifier: GPL-3.0-or-later
//! EFF-02, SAFE-02/04/06, VER-01/03/04. Single-pass zero overwrite with read-back.
use crate::{ErasePlan, Event, Identity, State};
use serde::Serialize;

pub const METHOD: &str = "Écrasement des blocs accessibles par des zéros, puis relecture";
pub const LIMITS: [&str; 4] = [
    "Les blocs de réserve et réalloués (SSD, clé USB, carte SD) ne peuvent pas être écrits ni vérifiés.",
    "Ce n'est pas l'effacement natif du contrôleur et ce rapport n'est pas un certificat.",
    "Une coupure laisse un résultat interrompu : le support n'est ni effacé de façon prouvée, ni intact. Ne le cédez pas.",
    "« Aucun fichier trouvé » après coup ne prouve pas l'effacement.",
];

/// The only door to a writable medium. Implementations live in the write assistant.
pub trait Target {
    /// Read the identity again from the hardware, never from a cache.
    fn identity(&mut self) -> std::io::Result<Identity>;
    fn lock(&mut self) -> std::io::Result<()>;
    fn write_at(&mut self, offset: u64, data: &[u8]) -> std::io::Result<()>;
    fn flush(&mut self) -> std::io::Result<()>;
    /// Must read from the medium, not from a write cache.
    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> std::io::Result<()>;
}

#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct Hazards {
    pub system: bool,
    pub mounted: bool,
    pub read_only: bool,
    /// Holds a source, destination or backup of a running task.
    pub in_use: bool,
    /// Another attached medium cannot be told apart from this one.
    pub ambiguous: bool,
}

/// SAFE-02, RG-14: every reason is reported, not only the first.
pub fn refusals(identity: &Identity, hazards: &Hazards) -> Vec<&'static str> {
    [
        (hazards.system, "SYSTEM_DISK"),
        (hazards.mounted, "VOLUME_MOUNTED"),
        (hazards.in_use, "DISK_IN_USE"),
        (hazards.read_only, "READ_ONLY"),
        (hazards.ambiguous, "IDENTITY_AMBIGUOUS"),
        (
            identity.size == 0 || identity.sector == 0,
            "INVALID_GEOMETRY",
        ),
        (identity.model.trim().is_empty(), "UNIDENTIFIED_DISK"),
    ]
    .into_iter()
    .filter_map(|(hit, code)| hit.then_some(code))
    .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verification {
    Full,
    /// One block out of `every`. Can never yield a verified success.
    Sampled {
        every: u32,
    },
}

/// VER-04 qualifications.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    VerifiedSuccess,
    Partial,
    Failed,
    Interrupted,
    Unverifiable,
}

#[derive(Debug, Serialize)]
pub struct Outcome {
    pub status: Status,
    pub state: String,
    pub method: &'static str,
    pub verification: &'static str,
    pub size: u64,
    pub written: u64,
    pub verified: u64,
    pub write_errors: u64,
    pub read_errors: u64,
    pub mismatches: u64,
    pub detail: Option<&'static str>,
    pub limits: [&'static str; 4],
}

const BLOCK: usize = 1 << 20;
/// A dying medium is not hammered.
const MAX_ERRORS: u64 = 64;

/// `proceed` is asked before each block; `false` records an interruption.
/// `plan` must already be confirmed with the exact phrase.
pub fn execute(
    plan: &mut ErasePlan,
    target: &mut dyn Target,
    verification: Verification,
    proceed: &mut dyn FnMut(u64, u64) -> bool,
) -> Outcome {
    let size = plan.target.size;
    let mut out = Outcome {
        status: Status::Failed,
        state: String::new(),
        method: METHOD,
        verification: match verification {
            Verification::Full => "full",
            Verification::Sampled { .. } => "sampled",
        },
        size,
        written: 0,
        verified: 0,
        write_errors: 0,
        read_errors: 0,
        mismatches: 0,
        detail: None,
        limits: LIMITS,
    };
    out.status = run(plan, target, verification, proceed, &mut out);
    out.state = format!("{:?}", plan.state);
    out
}

fn run(
    plan: &mut ErasePlan,
    target: &mut dyn Target,
    verification: Verification,
    proceed: &mut dyn FnMut(u64, u64) -> bool,
    out: &mut Outcome,
) -> Status {
    let size = plan.target.size;
    let sector = u64::from(plan.target.sector.max(1));
    let refuse = |out: &mut Outcome, why| {
        out.detail = Some(why);
        Status::Failed
    };
    if plan.state != State::Confirmed {
        plan.apply(Event::Lock { ok: false });
        return refuse(out, "NOT_CONFIRMED");
    }
    if !size.is_multiple_of(sector) || size == 0 {
        plan.apply(Event::Lock { ok: false });
        return refuse(out, "INVALID_GEOMETRY");
    }
    let locked = target.lock().is_ok();
    if plan.apply(Event::Lock { ok: locked }) != State::Locked {
        return refuse(out, "LOCK_REFUSED");
    }
    // Second identity check, after the lock (D3 p. 7).
    let Ok(seen) = target.identity() else {
        plan.apply(Event::Lock { ok: false });
        return refuse(out, "DEVICE_GONE");
    };
    if plan.apply(Event::Revalidate { seen: &seen }) != State::Running {
        return refuse(out, "IDENTITY_CHANGED");
    }

    let zeros = vec![0u8; BLOCK];
    let mut offset = 0;
    while offset < size {
        if !proceed(offset, size * 2) {
            plan.apply(Event::Interrupted);
            return Status::Interrupted;
        }
        let n = (size - offset).min(BLOCK as u64) as usize;
        if target.write_at(offset, &zeros[..n]).is_ok() {
            out.written += n as u64;
        } else {
            out.write_errors += 1;
            if out.write_errors >= MAX_ERRORS {
                break;
            }
        }
        offset += n as u64;
    }
    if target.flush().is_err() {
        out.write_errors += 1;
    }
    if plan.apply(Event::Finished {
        errors: out.write_errors,
    }) != State::Verifying
    {
        out.detail = Some("WRITE_ERRORS");
        return if out.written == 0 {
            Status::Failed
        } else {
            Status::Partial
        };
    }

    let step = match verification {
        Verification::Full => 1,
        Verification::Sampled { every } => u64::from(every.max(2)),
    };
    let mut buf = vec![0u8; BLOCK];
    let blocks = size.div_ceil(BLOCK as u64);
    for index in 0..blocks {
        // Sampling always includes the first and last blocks.
        if index % step != 0 && index != blocks - 1 {
            continue;
        }
        let offset = index * BLOCK as u64;
        if !proceed(size + offset, size * 2) {
            plan.apply(Event::Interrupted);
            return Status::Interrupted;
        }
        let n = (size - offset).min(BLOCK as u64) as usize;
        buf[..n].fill(0xff);
        if target.read_at(offset, &mut buf[..n]).is_err() {
            out.read_errors += 1;
            if out.read_errors >= MAX_ERRORS {
                break;
            }
            continue;
        }
        if buf[..n].iter().any(|b| *b != 0) {
            out.mismatches += 1;
        }
        out.verified += n as u64;
    }
    let state = plan.apply(Event::Verified {
        covered: out.verified,
        mismatches: out.mismatches,
    });
    match state {
        State::VerifiedSuccess => Status::VerifiedSuccess,
        State::Indeterminate => {
            out.detail = Some("VERIFICATION_INCOMPLETE");
            Status::Unverifiable
        }
        _ => {
            out.detail = Some("MISMATCH");
            Status::Failed
        }
    }
}
