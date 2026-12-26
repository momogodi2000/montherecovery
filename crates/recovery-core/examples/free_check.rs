// SPDX-License-Identifier: GPL-3.0-or-later
//! Checks that no live file of an image lies in the ranges reported free.
//! usage: cargo run -p recovery-core --example free_check -- <image>...
use recovery_core::block::ImageSource;

fn main() {
    for path in std::env::args().skip(1) {
        let src = ImageSource::open(path.as_ref(), 512).expect("open image");
        let free = recovery_core::free::ranges(&src);
        let (mut live, mut overlaps) = (0, 0);
        recovery_core::quick::list(&src, &mut |e| {
            if !e.deleted {
                live += 1;
                overlaps += e
                    .extents
                    .iter()
                    .filter(|x| {
                        free.iter()
                            .any(|&(a, b)| x.offset < b && x.offset + x.bytes > a)
                    })
                    .count();
            }
            Ok(())
        })
        .expect("list files");
        let bytes: u64 = free.iter().map(|(a, b)| b - a).sum();
        println!(
            "{path}: {live} live files, {overlaps} overlapping extents, {}% free",
            bytes * 100 / std::fs::metadata(&path).expect("size").len()
        );
        assert!(overlaps == 0 && live > 0);
    }
}
