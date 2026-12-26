// SPDX-License-Identifier: GPL-3.0-or-later
//! T04, T05, VER-01/04 on in-memory media with injected faults.
use sanitize::engine::{execute, refusals, Hazards, Outcome, Status, Target, Verification};
use sanitize::{ErasePlan, Event, Identity};
use std::io::{Error, Result};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Fault {
    None,
    Lock,
    Substituted,
    Gone,
    Write,
    Flush,
    Read,
    IgnoredWrite,
}

struct Memory {
    data: Vec<u8>,
    fault: Fault,
    writes: u32,
}
const SIZE: usize = 5 * (1 << 20) + 512;
fn identity() -> Identity {
    Identity {
        model: "USB LABO".into(),
        serial: Some("A1".into()),
        size: SIZE as u64,
        sector: 512,
        physical_sector: 512,
        metadata: "m".into(),
    }
}
impl Target for Memory {
    fn identity(&mut self) -> Result<Identity> {
        match self.fault {
            Fault::Gone => Err(Error::other("gone")),
            Fault::Substituted => Ok(Identity {
                serial: Some("B2".into()),
                ..identity()
            }),
            _ => Ok(identity()),
        }
    }
    fn lock(&mut self) -> Result<()> {
        (self.fault != Fault::Lock)
            .then_some(())
            .ok_or_else(|| Error::other("locked"))
    }
    fn write_at(&mut self, offset: u64, data: &[u8]) -> Result<()> {
        self.writes += 1;
        if self.fault == Fault::Write && self.writes == 3 {
            return Err(Error::other("write"));
        }
        if !(self.fault == Fault::IgnoredWrite && self.writes == 4) {
            self.data[offset as usize..][..data.len()].copy_from_slice(data);
        }
        Ok(())
    }
    fn flush(&mut self) -> Result<()> {
        (self.fault != Fault::Flush)
            .then_some(())
            .ok_or_else(|| Error::other("flush"))
    }
    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> Result<()> {
        if self.fault == Fault::Read && offset > 0 {
            return Err(Error::other("read"));
        }
        buf.copy_from_slice(&self.data[offset as usize..][..buf.len()]);
        Ok(())
    }
}

fn run(fault: Fault, mode: Verification, stop_after: u32) -> (Outcome, Memory) {
    let mut media = Memory {
        data: vec![0xAB; SIZE],
        fault,
        writes: 0,
    };
    let mut plan = ErasePlan::new(identity());
    plan.apply(Event::Confirm {
        typed: "EFFACER USB LABO",
    });
    let mut calls = 0;
    let out = execute(&mut plan, &mut media, mode, &mut |_, _| {
        calls += 1;
        calls <= stop_after
    });
    (out, media)
}

#[test]
fn only_a_complete_overwrite_and_read_back_succeeds() {
    let (out, media) = run(Fault::None, Verification::Full, u32::MAX);
    assert_eq!(out.status, Status::VerifiedSuccess);
    assert_eq!((out.written, out.verified), (SIZE as u64, SIZE as u64));
    assert!(media.data.iter().all(|b| *b == 0));
    let (out, _) = run(Fault::None, Verification::Sampled { every: 4 }, u32::MAX);
    assert_eq!(out.status, Status::Unverifiable);
    assert!(out.verified < out.size);
}

#[test]
fn no_injected_fault_ever_reports_success() {
    for fault in [
        Fault::Lock,
        Fault::Substituted,
        Fault::Gone,
        Fault::Write,
        Fault::Flush,
        Fault::Read,
        Fault::IgnoredWrite,
    ] {
        let (out, _) = run(fault, Verification::Full, u32::MAX);
        assert_ne!(out.status, Status::VerifiedSuccess, "{fault:?}");
    }
    // An interruption before any block, during writing and during read-back.
    for stop in [0, 2, 8] {
        let (out, _) = run(Fault::None, Verification::Full, stop);
        assert_eq!(out.status, Status::Interrupted, "stop {stop}");
    }
}

#[test]
fn substitution_and_refused_lock_write_nothing() {
    for fault in [Fault::Lock, Fault::Substituted, Fault::Gone] {
        let (_, media) = run(fault, Verification::Full, u32::MAX);
        assert_eq!(media.writes, 0, "{fault:?}");
        assert!(media.data.iter().all(|b| *b == 0xAB));
    }
}

#[test]
fn unconfirmed_plan_writes_nothing() {
    let mut media = Memory {
        data: vec![1; SIZE],
        fault: Fault::None,
        writes: 0,
    };
    let mut plan = ErasePlan::new(identity());
    let out = execute(&mut plan, &mut media, Verification::Full, &mut |_, _| true);
    assert_eq!((out.status, media.writes), (Status::Failed, 0));
}

#[test]
fn every_hazard_is_reported() {
    let all = Hazards {
        system: true,
        mounted: true,
        read_only: true,
        in_use: true,
        ambiguous: true,
    };
    assert_eq!(refusals(&identity(), &all).len(), 5);
    assert!(refusals(&identity(), &Hazards::default()).is_empty());
    assert_eq!(refusals(&Identity::default(), &Hazards::default()).len(), 2);
}
