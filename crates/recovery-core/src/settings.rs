// SPDX-License-Identifier: GPL-3.0-or-later
//! D5 p. 7 `config.toml`. Unknown keys and out-of-range values are rejected, never guessed.
use serde::{Deserialize, Serialize};
use std::{fs, io::Write, path::Path};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ResourceMode {
    #[default]
    Eco,
    Normal,
    Fast,
}
impl ResourceMode {
    pub fn delay(self) -> std::time::Duration {
        std::time::Duration::from_micros(match self {
            Self::Eco => 1500,
            Self::Normal | Self::Fast => 0,
        })
    }
    pub fn preview_bytes(self) -> u64 {
        match self {
            Self::Eco => 512 << 10,
            Self::Normal => 2 << 20,
            Self::Fast => 4 << 20,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub version: u32,
    pub resource_mode: ResourceMode,
    pub langue: String,
    pub memoire_max_mio: u32,
    pub masquer_chemins: bool,
    pub conserver_journaux_jours: u32,
    pub simulation_effacement: bool,
    /// Version of the first-run guide already completed; 0 means never.
    pub onboarding_version: u32,
    /// Keep the computer awake during scans, images and exports.
    pub eviter_veille: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: 1,
            resource_mode: ResourceMode::Eco,
            langue: "fr".into(),
            memoire_max_mio: 512,
            masquer_chemins: true,
            conserver_journaux_jours: 30,
            simulation_effacement: true,
            onboarding_version: 0,
            eviter_veille: true,
        }
    }
}

impl Settings {
    fn check(self) -> Result<Self, &'static str> {
        let ok = self.version == 1
            && matches!(self.langue.as_str(), "fr" | "en")
            && (128..=4096).contains(&self.memoire_max_mio)
            && self.conserver_journaux_jours <= 3650
            && self.onboarding_version <= 100;
        ok.then_some(self).ok_or("SETTINGS_INVALID")
    }

    /// A missing file yields the safe defaults.
    pub fn load(path: &Path) -> Result<Self, &'static str> {
        match fs::read_to_string(path) {
            Ok(text) if text.len() <= 4096 => toml::from_str::<Self>(&text)
                .map_err(|_| "SETTINGS_INVALID")?
                .check(),
            Ok(_) => Err("SETTINGS_INVALID"),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(_) => Err("SETTINGS_INVALID"),
        }
    }

    pub fn save(&self, path: &Path) -> Result<(), &'static str> {
        self.clone().check()?;
        let dir = path.parent().ok_or("SETTINGS_INVALID")?;
        let text = toml::to_string(self).map_err(|_| "SETTINGS_INVALID")?;
        let mut file = tempfile::NamedTempFile::new_in(dir).map_err(|_| "IO_ERROR")?;
        file.write_all(text.as_bytes()).map_err(|_| "IO_ERROR")?;
        file.persist(path).map_err(|_| "IO_ERROR")?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_round_trip_and_hostile_values_are_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        assert_eq!(Settings::load(&path).unwrap(), Settings::default());
        let mut s = Settings {
            langue: "en".into(),
            ..Settings::default()
        };
        s.save(&path).unwrap();
        assert_eq!(Settings::load(&path).unwrap(), s);
        s.memoire_max_mio = 1;
        assert!(s.save(&path).is_err());
        // A 0.1.0 file has no onboarding key and still loads.
        std::fs::write(&path, "version = 1\nlangue = \"en\"").unwrap();
        assert_eq!(Settings::load(&path).unwrap().onboarding_version, 0);
        std::fs::write(&path, "commande = \"format\"").unwrap();
        assert!(Settings::load(&path).is_err());
    }
}
