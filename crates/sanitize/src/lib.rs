// SPDX-License-Identifier: GPL-3.0-or-later
//! Machine d'états et moteur d'effacement. Ce crate n'ouvre aucun périphérique :
//! il n'agit qu'à travers le trait [`engine::Target`] fourni par l'assistant d'écriture.
pub mod engine;

/// D3 p. 15 : modèle, série, capacité, secteurs et empreinte de métadonnées.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Identity {
    pub model: String,
    pub serial: Option<String>,
    pub size: u64,
    #[serde(default)]
    pub sector: u32,
    #[serde(default)]
    pub physical_sector: u32,
    #[serde(default)]
    pub metadata: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Planned,
    Confirmed,
    Locked,
    Running,
    Verifying,
    VerifiedSuccess,
    Failed,
    Indeterminate,
}

#[derive(Debug)]
pub enum Event<'a> {
    Confirm { typed: &'a str },
    Lock { ok: bool },
    Revalidate { seen: &'a Identity },
    Finished { errors: u64 },
    Interrupted,
    Verified { covered: u64, mismatches: u64 },
}

pub struct ErasePlan {
    pub target: Identity,
    pub phrase: String,
    pub state: State,
}

impl ErasePlan {
    pub fn new(target: Identity) -> Self {
        let phrase = format!("EFFACER {}", target.model);
        Self {
            target,
            phrase,
            state: State::Planned,
        }
    }

    /// Toute transition non prévue mène à l'échec, jamais à un succès implicite.
    pub fn apply(&mut self, e: Event) -> State {
        use State::*;
        self.state = match (self.state, e) {
            (s @ (VerifiedSuccess | Failed | Indeterminate), _) => s,
            (Planned, Event::Confirm { typed }) if typed == self.phrase => Confirmed,
            (Confirmed, Event::Lock { ok: true }) => Locked,
            (Locked, Event::Revalidate { seen }) if *seen == self.target => Running,
            (Running, Event::Finished { errors: 0 }) => Verifying,
            (Running | Verifying, Event::Interrupted) => Indeterminate,
            (
                Verifying,
                Event::Verified {
                    covered,
                    mismatches: 0,
                },
            ) if covered == self.target.size => VerifiedSuccess,
            (Verifying, Event::Verified { mismatches: 0, .. }) => Indeterminate,
            _ => Failed,
        };
        self.state
    }
}
