// SPDX-License-Identifier: GPL-3.0-or-later
//! UC5 and the L6 exit condition: interruption at every stage and every file.
use recovery_core::block::{files::invalid, BlockSource};
use std::{cell::Cell, fs, path::Path};
use storage_manager::{plan, DirTree, Migration, ProblemKind, Result, Stage, TargetFs, Tree};

struct Fake(Vec<(&'static str, u64)>);
impl Tree for Fake {
    fn files(&self) -> Result<Vec<(String, u64)>> {
        Ok(self.0.iter().map(|(p, s)| (p.to_string(), *s)).collect())
    }
    fn with_file(&self, _: &str, _: &mut dyn FnMut(&dyn BlockSource) -> Result<()>) -> Result<()> {
        Err(invalid("unused"))
    }
}

fn source(dir: &Path) {
    fs::create_dir_all(dir.join("photos")).unwrap();
    fs::write(dir.join("photos/a.bin"), vec![1; 3000]).unwrap();
    fs::write(dir.join("photos/b.bin"), vec![2; 150_000]).unwrap();
    fs::write(dir.join("notes.txt"), b"bonjour").unwrap();
    fs::write(dir.join("empty"), b"").unwrap();
}

fn snapshot(dir: &Path) -> Vec<(String, String)> {
    let tree = DirTree::new(dir).unwrap();
    tree.files()
        .unwrap()
        .into_iter()
        .map(|(p, _)| {
            let digest = tree.digest(&p).unwrap();
            (p, digest)
        })
        .collect()
}

#[test]
fn problems_are_listed_and_block_until_resolved() {
    let tree = Fake(vec![
        ("Photo.jpg", 1),
        ("photo.jpg", 1),
        ("bad:name.txt", 1),
        ("big.iso", 5 << 30),
    ]);
    let p = plan(&tree, TargetFs::Fat32, 10, true).unwrap();
    for kind in [
        ProblemKind::Collision,
        ProblemKind::ForbiddenName,
        ProblemKind::TooLarge,
        ProblemKind::NoSpace,
    ] {
        assert!(p.problems.iter().any(|x| x.kind == kind), "{kind:?}");
    }
    assert!(!p.can_start());
    assert_eq!(p.files[1].stored, "photo (2).jpg");
    let tree = Fake(vec![("Photo.jpg", 1), ("photo.jpg", 1)]);
    assert!(!plan(&tree, TargetFs::Exfat, 10, false).unwrap().can_start());
    assert!(plan(&tree, TargetFs::Exfat, 10, true).unwrap().can_start());
}

/// Drive the whole workflow; `stop_at` interrupts the n-th checkpoint once.
fn run(stop_at: usize) -> (usize, bool) {
    let src = tempfile::tempdir().unwrap();
    let backup = tempfile::tempdir().unwrap();
    let volume = tempfile::tempdir().unwrap();
    source(src.path());
    let original = snapshot(src.path());
    let tree = DirTree::new(src.path()).unwrap();
    let p = plan(&tree, TargetFs::Exfat, u64::MAX, false).unwrap();
    Migration::start(backup.path(), "CLE", &p).unwrap();
    let seen = Cell::new(0);
    let mut check = |_: Stage, _: usize| {
        seen.set(seen.get() + 1);
        if seen.get() == stop_at {
            Err(invalid("INTERRUPTED"))
        } else {
            Ok(())
        }
    };
    let mut interrupted = false;
    let folder = backup.path();
    for _ in 0..3 {
        // A restart only trusts what the journal says.
        let mut m = Migration::load(folder).unwrap();
        let result: Result<()> = (|| {
            if m.stage <= Stage::Copied {
                m.copy(folder, &tree, &mut check)?;
                m.compare(folder, &tree, &mut check)?;
            }
            if m.stage == Stage::Compared {
                let phrase = m.phrase();
                m.authorize(folder, &phrase, &mut check)?;
            }
            if m.stage == Stage::Authorized {
                m.confirm_reformatted(folder, volume.path(), &mut check)?;
            }
            if m.stage <= Stage::Restored {
                m.restore(folder, volume.path(), &mut check)?;
                m.verify(folder, volume.path(), &mut check)?;
            }
            Ok(())
        })();
        // Source and verified backup are intact after any interruption (O4).
        assert_eq!(snapshot(src.path()), original);
        if Migration::load(folder).unwrap().stage >= Stage::Compared {
            assert_eq!(snapshot(&folder.join("data")), original);
        }
        match result {
            Ok(()) => break,
            Err(_) => interrupted = true,
        }
    }
    assert_eq!(Migration::load(folder).unwrap().stage, Stage::Verified);
    assert_eq!(snapshot(volume.path()), original);
    (seen.get(), interrupted)
}

#[test]
fn interruption_at_every_checkpoint_resumes_to_a_verified_result() {
    let (checkpoints, _) = run(0);
    assert!(checkpoints > 20);
    for stop in 1..=checkpoints {
        assert!(run(stop).1, "checkpoint {stop} was not reached");
    }
}

#[test]
fn reformatting_is_impossible_without_a_successful_comparison() {
    let src = tempfile::tempdir().unwrap();
    let backup = tempfile::tempdir().unwrap();
    source(src.path());
    let tree = DirTree::new(src.path()).unwrap();
    let p = plan(&tree, TargetFs::Exfat, u64::MAX, false).unwrap();
    let mut m = Migration::start(backup.path(), "CLE", &p).unwrap();
    let mut go = |_: Stage, _: usize| Ok(());
    let phrase = m.phrase();
    assert!(m.authorize(backup.path(), &phrase, &mut go).is_err());
    m.copy(backup.path(), &tree, &mut go).unwrap();
    assert!(m.authorize(backup.path(), &phrase, &mut go).is_err());
    // A single differing byte keeps the gate closed.
    fs::write(backup.path().join("data/notes.txt"), b"bonjouR").unwrap();
    assert!(m.compare(backup.path(), &tree, &mut go).is_err());
    assert_eq!(Migration::load(backup.path()).unwrap().stage, Stage::Copied);
    assert!(m.authorize(backup.path(), &phrase, &mut go).is_err());
    fs::write(backup.path().join("data/notes.txt"), b"bonjour").unwrap();
    m.compare(backup.path(), &tree, &mut go).unwrap();
    assert!(m
        .authorize(backup.path(), "REFORMATER autre", &mut go)
        .is_err());
    m.authorize(backup.path(), &phrase, &mut go).unwrap();
    // A volume that still holds files is not a reformatted one.
    assert!(m
        .confirm_reformatted(backup.path(), src.path(), &mut go)
        .is_err());
}
