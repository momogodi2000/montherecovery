// SPDX-License-Identifier: GPL-3.0-or-later
//! Stable error codes with a safe next action (D3 p. 12), shared by the CLI and the desktop.
use block_io::BlockError;
use std::io::ErrorKind;

/// Map any engine error to a stable code. Parser details stay available as free text.
pub fn code(error: &BlockError) -> &'static str {
    match error {
        BlockError::Invalid(s) => s,
        BlockError::OutOfBounds { .. } => "OUT_OF_BOUNDS",
        BlockError::Io(e) => match e.kind() {
            ErrorKind::PermissionDenied => "ACCESS_DENIED",
            ErrorKind::AlreadyExists => "EXISTS",
            ErrorKind::NotFound => "DEVICE_GONE",
            ErrorKind::StorageFull => "NO_SPACE",
            _ => "IO_ERROR",
        },
    }
}

#[derive(Debug, Clone, Copy, serde::Serialize)]
pub struct Guidance {
    pub message_fr: &'static str,
    pub message_en: &'static str,
    pub action_fr: &'static str,
    pub action_en: &'static str,
}

const fn g(
    message_fr: &'static str,
    message_en: &'static str,
    action_fr: &'static str,
    action_en: &'static str,
) -> Guidance {
    Guidance {
        message_fr,
        message_en,
        action_fr,
        action_en,
    }
}

/// Every error proposes a safe action (D3 p. 18). Unknown codes never suggest formatting.
pub fn guidance(code: &str) -> Guidance {
    match code {
        "ACCESS_DENIED" => g(
            "Droits insuffisants.",
            "Insufficient rights.",
            "Relancez l’opération et acceptez la demande d’élévation, ou utilisez une image RAW.",
            "Run again and accept the elevation prompt, or use a RAW image.",
        ),
        "DEVICE_GONE" => g(
            "Support retiré ou indisponible.",
            "Drive removed or unavailable.",
            "Reconnectez-le ; son identité sera vérifiée.",
            "Reconnect it; its identity will be checked.",
        ),
        "IDENTITY_CHANGED" => g(
            "Un autre support a été détecté.",
            "A different drive was detected.",
            "Refaites la sélection du support d’origine.",
            "Select the original drive again.",
        ),
        "OUT_OF_BOUNDS" => g(
            "Une structure pointe hors du support.",
            "A structure points outside the drive.",
            "Passez à l’analyse profonde.",
            "Switch to a deep scan.",
        ),
        "UNSUPPORTED_FEATURE" => g(
            "Fonction de format inconnue.",
            "Unknown format feature.",
            "Consultez la matrice de compatibilité ou lancez l’analyse profonde.",
            "Check the compatibility matrix or run a deep scan.",
        ),
        "DEST_SAME_DISK" => g(
            "La destination se trouve sur le support source.",
            "The destination is on the source drive.",
            "Choisissez un autre disque physique.",
            "Choose a different physical drive.",
        ),
        "NO_SPACE" => g(
            "Espace insuffisant.",
            "Not enough space.",
            "Libérez de l’espace ou réduisez la sélection.",
            "Free some space or reduce the selection.",
        ),
        "HASH_MISMATCH" => g(
            "La copie diffère de la source.",
            "The copy differs from the source.",
            "Recommencez ; le reformatage reste bloqué.",
            "Try again; reformatting stays blocked.",
        ),
        "UNKNOWN_DISK" => g(
            "Disque non identifiable.",
            "The disk cannot be identified.",
            "Utilisez un disque local distinct (les lecteurs réseau et virtuels sont refusés).",
            "Use a separate local disk (network and virtual drives are refused).",
        ),
        "EXISTS" => g(
            "Le fichier existe déjà.",
            "The file already exists.",
            "Choisissez un autre dossier ; rien n’est remplacé.",
            "Choose another folder; nothing is overwritten.",
        ),
        "STOP_DEVICE_ERRORS" => g(
            "Erreurs de lecture répétées.",
            "Repeated read errors.",
            "Arrêtez le support et consultez un spécialiste.",
            "Power off the drive and contact a specialist.",
        ),
        "PREVIEW_UNAVAILABLE"=>g(
            "L’aperçu isolé est indisponible.",
            "Isolated preview is unavailable.",
            "Fermez l’aperçu et vérifiez l’installation. N’ouvrez pas directement un fichier inconnu.",
            "Close the preview and check the installation. Avoid opening unknown files directly.",
        ),
        "READER_UNAVAILABLE" => g(
            "Assistant de lecture indisponible ou autorisation refusée.",
            "Read assistant unavailable or permission denied.",
            "Utilisez une image RAW ou vérifiez l’installation de l’assistant.",
            "Use a RAW image or check the reader installation.",
        ),
        "BUSY" => g(
            "Une opération est déjà en cours.",
            "An operation is already running.",
            "Attendez sa fin ou annulez-la depuis les sessions.",
            "Wait for it or cancel it from Sessions.",
        ),
        _ => g(
            "Opération impossible.",
            "The operation failed.",
            "Vérifiez la source et les droits. Ne formatez pas le support.",
            "Check the source and permissions. Do not format the drive.",
        ),
    }
}
