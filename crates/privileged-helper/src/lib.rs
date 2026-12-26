// SPDX-License-Identifier: GPL-3.0-or-later
//! D3 p. 7, 15: the write assistant. Typed, versioned, size-limited messages; a frozen plan;
//! a single-use, short-lived token; identity read again after the lock.
#[cfg(feature = "device-write")]
pub mod device;
pub mod format;
pub mod image;

use sanitize::{
    engine::{execute, refusals, Hazards, Outcome, Target, Verification, LIMITS, METHOD},
    ErasePlan, Event, Identity, State,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::time::{Duration, Instant};

pub const MAX_MESSAGE: usize = 4096;
/// RG-15: one plan, one support, a limited time.
pub const TOKEN_LIFETIME: Duration = Duration::from_secs(120);

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    v: u8,
    id: u64,
    #[serde(flatten)]
    command: Command,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "cmd", content = "params", rename_all = "snake_case")]
enum Command {
    Format(format::Format),
    ConfirmFormat {
        plan_id: u64,
        phrase: String,
    },
    RequestErasePlan {
        target: String,
    },
    ConfirmErasePlan {
        plan_id: u64,
        phrase: String,
    },
    Execute {
        token: String,
        #[serde(default)]
        sample_every: Option<u32>,
    },
}

/// What a backend reports about a candidate target before anything is written.
pub struct Opened {
    pub target: Box<dyn Target>,
    pub identity: Identity,
    pub hazards: Hazards,
    /// False makes execution a simulation: nothing is opened for writing.
    pub writable: bool,
}

pub trait Backend {
    /// `name` is interpreted by the backend; it is never passed to a shell.
    fn open(&mut self, name: &str) -> Result<Opened, &'static str>;
}

struct Formatting {
    id: u64,
    request: format::Format,
    expected: Identity,
    token: Option<(String, Instant)>,
}
struct Pending {
    id: u64,
    plan: ErasePlan,
    opened: Opened,
    token: Option<(String, Instant)>,
}

pub struct Session<B> {
    backend: B,
    pending: Option<Pending>,
    formatting: Option<Formatting>,
    next: u64,
    clock: Box<dyn Fn() -> Instant>,
}

/// Unguessable without being a general-purpose secret: the channel is private to the parent.
fn token(seed: u64) -> String {
    let mut h = Sha256::new();
    for _ in 0..4 {
        // RandomState is seeded by the operating system.
        let state = std::collections::hash_map::RandomState::new();
        h.update(std::hash::BuildHasher::hash_one(&state, seed).to_le_bytes());
    }
    format!("{:x}", h.finalize())
}

impl<B: Backend> Session<B> {
    pub fn new(backend: B) -> Self {
        Self::with_clock(backend, Box::new(Instant::now))
    }

    pub fn with_clock(backend: B, clock: Box<dyn Fn() -> Instant>) -> Self {
        Self {
            backend,
            pending: None,
            formatting: None,
            next: 0,
            clock,
        }
    }

    /// One request line in, one response out. Unknown versions and fields are refused.
    pub fn handle(&mut self, line: &str, progress: &mut dyn FnMut(u64, u64) -> bool) -> Value {
        let fail = |id: u64, code: &str| json!({"v":1,"id":id,"ok":false,"error":{"code":code}});
        if line.len() > MAX_MESSAGE {
            return fail(0, "MESSAGE_TOO_LARGE");
        }
        let Ok(request) = serde_json::from_str::<Request>(line) else {
            return fail(0, "BAD_REQUEST");
        };
        if request.v != 1 {
            return fail(request.id, "VERSION");
        }
        match self.run(request.command, progress) {
            Ok(data) => json!({"v":1,"id":request.id,"ok":true,"data":data}),
            Err(code) => fail(request.id, code),
        }
    }

    fn run(
        &mut self,
        command: Command,
        progress: &mut dyn FnMut(u64, u64) -> bool,
    ) -> Result<Value, &'static str> {
        match command {
            Command::Format(request) => {
                self.pending = None;
                self.formatting = None;
                let opened = request.check(&mut self.backend)?;
                self.next = self.next.checked_add(1).ok_or("BAD_REQUEST")?;
                let data = json!({"plan_id":self.next,"identity":opened.identity,"phrase":request.phrase(),"filesystem":request.filesystem,"simulation":!writes_format(&request, opened.writable),"secure_erasure":false});
                self.formatting = Some(Formatting {
                    id: self.next,
                    request,
                    expected: opened.identity,
                    token: None,
                });
                Ok(data)
            }
            Command::ConfirmFormat { plan_id, phrase } => {
                let mut plan = self
                    .formatting
                    .take()
                    .filter(|p| p.id == plan_id && p.token.is_none())
                    .ok_or("UNKNOWN_PLAN")?;
                if plan.request.phrase() != phrase {
                    return Err("PHRASE_MISMATCH");
                }
                let value = token(plan_id);
                plan.token = Some((value.clone(), (self.clock)() + TOKEN_LIFETIME));
                self.formatting = Some(plan);
                Ok(json!({"token":value,"expires_in":TOKEN_LIFETIME.as_secs()}))
            }
            Command::RequestErasePlan { target } => {
                self.formatting = None;
                self.pending = None;
                let mut opened = self.backend.open(&target)?;
                let refused = refusals(&opened.identity, &opened.hazards);
                let plan = ErasePlan::new(opened.identity.clone());
                self.next += 1;
                let data = PlanView {
                    plan_id: self.next,
                    identity: opened.identity.clone(),
                    method: METHOD,
                    limits: LIMITS,
                    phrase: plan.phrase.clone(),
                    simulation: !opened.writable,
                    refusals: refused.clone(),
                };
                // A refused target gets an explanation and no plan to confirm.
                if refused.is_empty() {
                    opened.identity = plan.target.clone();
                    self.pending = Some(Pending {
                        id: self.next,
                        plan,
                        opened,
                        token: None,
                    });
                }
                serde_json::to_value(data).map_err(|_| "BAD_REQUEST")
            }
            Command::ConfirmErasePlan { plan_id, phrase } => {
                let pending = self
                    .pending
                    .as_mut()
                    .filter(|p| p.id == plan_id && p.token.is_none())
                    .ok_or("UNKNOWN_PLAN")?;
                if pending.plan.apply(Event::Confirm { typed: &phrase }) != State::Confirmed {
                    self.pending = None;
                    return Err("PHRASE_MISMATCH");
                }
                let value = token(plan_id);
                pending.token = Some((value.clone(), (self.clock)() + TOKEN_LIFETIME));
                Ok(json!({"token":value,"expires_in":TOKEN_LIFETIME.as_secs()}))
            }
            Command::Execute {
                token,
                sample_every,
            } => {
                if let Some(plan) = self.formatting.take() {
                    let (expected, deadline) = plan.token.ok_or("NOT_CONFIRMED")?;
                    if token != expected || sample_every.is_some() {
                        return Err("BAD_TOKEN");
                    }
                    if (self.clock)() >= deadline {
                        return Err("TOKEN_EXPIRED");
                    }
                    let mut current = plan.request.check(&mut self.backend)?;
                    if current.identity != plan.expected
                        || current.target.identity().map_err(|_| "DEVICE_GONE")? != plan.expected
                    {
                        return Err("IDENTITY_CHANGED");
                    }
                    if writes_format(&plan.request, current.writable) {
                        // The formatter opens the device itself: ours must be closed.
                        drop(current);
                        #[cfg(all(
                            feature = "device-format",
                            feature = "device-write",
                            target_os = "linux"
                        ))]
                        format::format_block_device(
                            plan.request.target.trim_start_matches("disk:"),
                            plan.request.filesystem,
                            &plan.request.label,
                        )?;
                        return Ok(
                            json!({"simulation":false,"event":"FORMATTED","secure_erasure":false}),
                        );
                    }
                    return Ok(
                        json!({"simulation":true,"event":"FORMAT_SIMULATED","bytes_written":0,"secure_erasure":false}),
                    );
                }
                // Taking the plan first makes any replay fail, whatever happens next.
                let mut pending = self.pending.take().ok_or("UNKNOWN_PLAN")?;
                let (expected, deadline) = pending.token.take().ok_or("NOT_CONFIRMED")?;
                if token != expected {
                    return Err("BAD_TOKEN");
                }
                if (self.clock)() > deadline {
                    return Err("TOKEN_EXPIRED");
                }
                if !pending.opened.writable {
                    return Ok(
                        json!({"simulation":true,"bytes_written":0,"size":pending.plan.target.size}),
                    );
                }
                let verification = match sample_every {
                    Some(every) => Verification::Sampled { every },
                    None => Verification::Full,
                };
                let outcome: Outcome = execute(
                    &mut pending.plan,
                    pending.opened.target.as_mut(),
                    verification,
                    progress,
                );
                serde_json::to_value(outcome).map_err(|_| "BAD_REQUEST")
            }
        }
    }
}

/// Real formatting needs both compile-time switches, Linux and a physical target.
/// Everything else, including every released package, is a simulation.
fn writes_format(request: &format::Format, writable: bool) -> bool {
    cfg!(all(
        feature = "device-format",
        feature = "device-write",
        target_os = "linux"
    )) && writable
        && request.target.starts_with("disk:")
}

#[derive(Serialize)]
struct PlanView {
    plan_id: u64,
    identity: Identity,
    method: &'static str,
    limits: [&'static str; 4],
    phrase: String,
    simulation: bool,
    refusals: Vec<&'static str>,
}
