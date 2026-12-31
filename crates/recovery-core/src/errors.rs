// SPDX-License-Identifier: GPL-3.0-or-later
//! Stable error codes with a safe next action (D3 p. 12), shared by the CLI and the desktop.
use block_io::BlockError;
use std::io::ErrorKind;

/// Map any engine error to a stable code. Parser details stay available as free text.
pub fn code(error: &BlockError) -> &'static str {
    match error {
        BlockError::Invalid(s) => s,
        BlockError::OutOfBounds { .. } => "OUT_OF_BOUNDS",
        BlockError::Io(e) if e.raw_os_error().is_some_and(in_use) => "DEVICE_BUSY",
        BlockError::Io(e) if e.raw_os_error().is_some_and(write_protected) => "WRITE_PROTECTED",
        BlockError::Io(e) => match e.kind() {
            ErrorKind::PermissionDenied => "ACCESS_DENIED",
            ErrorKind::AlreadyExists => "EXISTS",
            ErrorKind::NotFound => "DEVICE_GONE",
            ErrorKind::StorageFull => "NO_SPACE",
            ErrorKind::TimedOut => "DEVICE_TIMEOUT",
            _ => "IO_ERROR",
        },
    }
}

/// Sharing and lock violations on Windows, EBUSY on Linux.
fn in_use(native: i32) -> bool {
    if cfg!(windows) {
        matches!(native, 32 | 33)
    } else {
        native == 16
    }
}
fn write_protected(native: i32) -> bool {
    native == if cfg!(windows) { 19 } else { 30 }
}

/// The access an operation needs before this error can go away, when it is about access.
pub fn access(code: &str) -> Option<(&'static str, &'static str)> {
    match code {
        "ACCESS_DENIED" | "ELEVATION_REFUSED" => Some((
            "Lecture du disque physique, accordée par la fenêtre d’autorisation du système (UAC ou polkit).",
            "Reading the physical drive, granted by the system permission window (UAC or polkit).",
        )),
        "READER_NOT_INSTALLED" | "READER_UNAVAILABLE" => Some((
            "Assistant de lecture installé par l’installateur, puis votre autorisation.",
            "The read assistant placed by the installer, then your permission.",
        )),
        "DEVICE_BUSY" => Some((
            "Accès au support sans autre programme qui le tient ouvert.",
            "Access to the drive while no other program holds it.",
        )),
        "WRITE_PROTECTED" => Some((
            "Un support ou un dossier de destination où l’écriture est permise.",
            "A destination drive or folder that can be written to.",
        )),
        _ => None,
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
            "Choisissez de nouveau le support et acceptez la demande d’autorisation, ou utilisez une image RAW.",
            "Choose the drive again and accept the permission request, or use a RAW image.",
        ),
        "ELEVATION_REFUSED" => g(
            "La demande d’autorisation a été refusée ou fermée.",
            "The permission request was refused or closed.",
            "Réessayez et acceptez-la. Sans cet accord, travaillez sur une image RAW.",
            "Try again and accept it. Without it, work on a RAW image.",
        ),
        "READER_NOT_INSTALLED" => g(
            "L’assistant de lecture n’est pas installé à l’emplacement attendu.",
            "The read assistant is not installed where expected.",
            "Installez l’application avec son installateur Windows ou le paquet .deb ; les copies portables et AppImage ne lisent que les images.",
            "Install with the Windows installer or the .deb package; portable copies and AppImage only read images.",
        ),
        "DEVICE_BUSY" => g(
            "Le support est utilisé par un autre programme.",
            "Another program is using the drive.",
            "Fermez les fenêtres et logiciels qui l’utilisent, puis réessayez.",
            "Close the windows and programs using it, then try again.",
        ),
        "WRITE_PROTECTED" => g(
            "La destination est protégée en écriture.",
            "The destination is write protected.",
            "Retirez la protection ou choisissez un autre support.",
            "Remove the protection or choose another drive.",
        ),
        "NOT_REMOVABLE" => g(
            "Seuls les supports amovibles (USB, carte SD) peuvent être formatés.",
            "Only removable media (USB, SD card) can be formatted.",
            "Choisissez une clé USB, un disque USB ou une carte.",
            "Choose a USB key, a USB disk or a card.",
        ),
        "SYSTEM_DISK" => g(
            "Ce disque porte le système : il ne sera jamais formaté.",
            "This disk holds the system: it will never be formatted.",
            "Choisissez un autre support.",
            "Choose another drive.",
        ),
        "DISK_IN_USE" => g(
            "L’application ou ses données sont sur ce support.",
            "The application or its data is on this drive.",
            "Lancez l’application depuis un autre disque.",
            "Run the application from another disk.",
        ),
        "IDENTITY_AMBIGUOUS" => g(
            "Deux supports ne peuvent pas être distingués.",
            "Two drives cannot be told apart.",
            "Débranchez l’autre support identique, puis réessayez.",
            "Unplug the other identical drive, then try again.",
        ),
        "NO_DRIVE_LETTER" => g(
            "Ce support n’a pas de lettre de lecteur.",
            "This drive has no drive letter.",
            "Ouvrez la Gestion des disques de Windows (diskmgmt.msc). S'il y a une partition, attribuez-lui une lettre ; si le support est « non alloué », créez un nouveau volume simple. Puis actualisez.",
            "Open Windows Disk Management (diskmgmt.msc). If there is a partition, give it a letter; if the drive is \"unallocated\", create a new simple volume. Then refresh.",
        ),
        "SEVERAL_VOLUMES" => g(
            "Ce support contient plusieurs volumes.",
            "This drive holds several volumes.",
            "Cette version formate seulement les supports à un volume (une clé d’installation en a souvent plusieurs). Après avoir récupéré vos fichiers, supprimez les partitions dans la Gestion des disques, créez un seul volume, puis actualisez.",
            "This version only formats single-volume drives (an installation key often has several). After recovering your files, delete the partitions in Disk Management, create one volume, then refresh.",
        ),
        "VOLUME_MOUNTED" => g(
            "Le volume est monté.",
            "The volume is mounted.",
            "Démontez-le (sans débrancher le support), puis actualisez.",
            "Unmount it (without unplugging the drive), then refresh.",
        ),
        "FAT32_TOO_LARGE" => g(
            "Windows ne formate pas en FAT32 au-delà de 32 Go.",
            "Windows does not format FAT32 above 32 GB.",
            "Choisissez exFAT.",
            "Choose exFAT.",
        ),
        "PHRASE_MISMATCH" => g(
            "La phrase de confirmation ne correspond pas.",
            "The confirmation phrase does not match.",
            "Recopiez-la exactement.",
            "Type it exactly.",
        ),
        "FORMATTER_NOT_INSTALLED" => g(
            "L’assistant de formatage n’est pas installé à l’emplacement attendu.",
            "The formatting assistant is not installed where expected.",
            "Installez l’application avec son installateur Windows ou le paquet .deb.",
            "Install with the Windows installer or the .deb package.",
        ),
        "FORMAT_FAILED" => g(
            "Le formatage n’a pas abouti.",
            "Formatting did not complete.",
            "Ne débranchez pas pendant l’opération. Vérifiez qu’aucun programme n’utilise le support, puis réessayez.",
            "Do not unplug during the operation. Check that no program uses the drive, then try again.",
        ),
        "DEVICE_TIMEOUT" => g(
            "Le support ne répond pas à temps.",
            "The drive does not answer in time.",
            "Débranchez puis rebranchez le support, fermez les autres outils de disque, puis réessayez. S'il contient des fichiers importants, évitez d'insister.",
            "Unplug the drive and plug it back, close other disk tools, then try again. If it holds important files, do not keep trying.",
        ),
        "FORMAT_TIMEOUT" => g(
            "Le formatage n’a pas répondu en 10 minutes et a été arrêté.",
            "Formatting did not answer within 10 minutes and was stopped.",
            "Débranchez puis rebranchez le support et vérifiez-le dans le système. Il est peut-être défectueux ou protégé par un interrupteur.",
            "Unplug the drive, plug it back and check it in the system. It may be faulty or locked by a switch.",
        ),
        "CANCELLED" => g(
            "Opération annulée.",
            "Operation cancelled.",
            "Rien n’a été modifié sur la source.",
            "Nothing was changed on the source.",
        ),
        "PORTAL_UNAVAILABLE" => g(
            "Le portail officiel ne répond pas.",
            "The official portal does not answer.",
            "Vérifiez la connexion et réessayez plus tard. La récupération fonctionne sans Internet.",
            "Check the connection and try again later. Recovery works without the Internet.",
        ),
        "PORTAL_BUSY" => g(
            "Le portail reçoit trop de demandes.",
            "The portal is receiving too many requests.",
            "Attendez une minute puis réessayez.",
            "Wait a minute, then try again.",
        ),
        "PORTAL_CLOSED" => g(
            "Ce service n’est pas disponible pour le moment.",
            "This service is not available at the moment.",
            "Réessayez plus tard ou passez par le site monthenetwork.com.",
            "Try again later or use the website monthenetwork.com.",
        ),
        "PORTAL_REFUSED" => g(
            "Le portail a refusé la demande.",
            "The portal refused the request.",
            "Vérifiez l’adresse électronique et les champs, puis réessayez.",
            "Check the email address and the fields, then try again.",
        ),
        "DONATION_AMOUNT" => g(
            "Ce montant n’est pas accepté.",
            "This amount is not accepted.",
            "En XAF ou XOF : de 200 à 500 000. En EUR : de 1 à 750.",
            "In XAF or XOF: 200 to 500,000. In EUR: 1 to 750.",
        ),
        "DONATION_EXPIRED" => g(
            "Cette tentative de don ne peut plus être reprise.",
            "This donation attempt can no longer be resumed.",
            "Vérifiez son état, puis commencez un nouveau don si rien n’a été débité.",
            "Check its status, then start a new donation if nothing was charged.",
        ),
        "CHECKOUT_UNTRUSTED" => g(
            "La page de paiement annoncée n’est pas reconnue et n’a pas été ouverte.",
            "The announced checkout page is not recognised and was not opened.",
            "Ne payez rien depuis cette demande et signalez le problème.",
            "Pay nothing from this request and report the problem.",
        ),
        "ATTACHMENT_TYPE" => g(
            "Ce fichier n’est pas d’un type accepté.",
            "This file is not of an accepted type.",
            "Choisissez une image PNG ou JPEG, un PDF ou un texte (.txt, .log).",
            "Choose a PNG or JPEG image, a PDF or a text file (.txt, .log).",
        ),
        "ATTACHMENT_TOO_LARGE" => g(
            "Les pièces jointes dépassent 2 Mo.",
            "The attachments exceed 2 MB.",
            "Retirez un fichier ou choisissez-en un plus petit.",
            "Remove a file or choose a smaller one.",
        ),
        "ATTACHMENT_COUNT" => g(
            "Deux pièces jointes au maximum.",
            "Two attachments at most.",
            "Retirez-en une avant d’en ajouter une autre.",
            "Remove one before adding another.",
        ),
        "ATTACHMENT_REFUSED" => g(
            "Le portail a refusé une pièce jointe.",
            "The portal refused an attachment.",
            "Retirez les pièces jointes puis renvoyez la demande.",
            "Remove the attachments and send the request again.",
        ),
        "UPDATE_SIGNATURE" => g(
            "La signature de la mise à jour n’est pas reconnue.",
            "The update signature is not recognised.",
            "N’installez rien depuis cette annonce. Passez par les téléchargements officiels et signalez le problème.",
            "Install nothing from this announcement. Use the official downloads and report the problem.",
        ),
        "UPDATE_CORRUPT" => g(
            "Le fichier téléchargé ne correspond pas à la version annoncée.",
            "The downloaded file does not match the announced release.",
            "Il n’a pas été conservé. Relancez le téléchargement.",
            "It was not kept. Download it again.",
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

#[test]
fn every_access_error_says_what_is_needed() {
    for code in [
        "ACCESS_DENIED",
        "ELEVATION_REFUSED",
        "READER_NOT_INSTALLED",
        "READER_UNAVAILABLE",
        "DEVICE_BUSY",
        "WRITE_PROTECTED",
    ] {
        assert!(access(code).is_some(), "{code}");
        assert_ne!(
            guidance(code).message_en,
            guidance("?").message_en,
            "{code}"
        );
    }
    assert!(access("NO_SPACE").is_none());
}

#[test]
fn native_codes_become_stable_codes() {
    let io = |n| code(&BlockError::Io(std::io::Error::from_raw_os_error(n)));
    if cfg!(windows) {
        assert_eq!(
            (io(32), io(19), io(5)),
            ("DEVICE_BUSY", "WRITE_PROTECTED", "ACCESS_DENIED")
        );
    } else {
        assert_eq!(
            (io(16), io(30), io(13)),
            ("DEVICE_BUSY", "WRITE_PROTECTED", "ACCESS_DENIED")
        );
    }
}
