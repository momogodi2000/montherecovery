// SPDX-License-Identifier: GPL-3.0-or-later
//! Per-operation bounded read-ahead. Never share a cache across identity checks.
use crate::{BlockError, BlockSource};
use std::{collections::VecDeque, sync::Mutex};

const PAGE: usize = 1 << 20;
const CAP: usize = 4;
pub struct CachedSource<'a> {
    source: &'a dyn BlockSource,
    pages: Mutex<VecDeque<(u64, Vec<u8>)>>,
}

impl<'a> CachedSource<'a> {
    pub fn new(source: &'a dyn BlockSource) -> Self {
        Self {
            source,
            pages: Mutex::new(VecDeque::with_capacity(CAP)),
        }
    }
}
impl BlockSource for CachedSource<'_> {
    fn len(&self) -> u64 {
        self.source.len()
    }
    fn sector_size(&self) -> u32 {
        self.source.sector_size()
    }
    fn read_at(&self, mut offset: u64, mut out: &mut [u8]) -> Result<(), BlockError> {
        self.check(offset, out.len())?;
        while !out.is_empty() {
            let base = offset & !(PAGE as u64 - 1);
            let pos = (offset - base) as usize;
            let len = (self.len() - base).min(PAGE as u64) as usize;
            let take = out.len().min(len - pos);
            let (part, rest) = out.split_at_mut(take);
            if take == PAGE {
                self.source.read_at(offset, part)?;
            } else {
                let mut pages = self
                    .pages
                    .lock()
                    .map_err(|_| BlockError::Invalid("cache lock"))?;
                if let Some(hit) = pages.iter().position(|(key, _)| *key == base) {
                    pages.make_contiguous()[..=hit].rotate_right(1);
                } else {
                    let mut data = if pages.len() == CAP {
                        pages.pop_back().unwrap().1
                    } else {
                        Vec::new()
                    };
                    data.resize(len, 0);
                    if self.source.read_at(base, &mut data).is_err() {
                        // An unrelated damaged sector must not mask a readable range.
                        drop(pages);
                        self.source.read_at(offset, part)?;
                        offset += take as u64;
                        out = rest;
                        continue;
                    }
                    pages.push_front((base, data));
                }
                part.copy_from_slice(&pages[0].1[pos..pos + take]);
            }
            offset += take as u64;
            out = rest;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    struct Input(Cell<u32>);
    impl BlockSource for Input {
        fn len(&self) -> u64 {
            (PAGE * 6 + 17) as u64
        }
        fn sector_size(&self) -> u32 {
            512
        }
        fn read_at(&self, offset: u64, out: &mut [u8]) -> Result<(), BlockError> {
            self.check(offset, out.len())?;
            self.0.set(self.0.get() + 1);
            if offset == 0 && out.len() > 100 {
                return Err(BlockError::Invalid("sector"));
            }
            out.fill((offset / PAGE as u64) as u8);
            Ok(())
        }
    }
    #[test]
    fn bounded_reads_and_eviction() {
        let input = Input(Cell::new(0));
        let cache = CachedSource::new(&input);
        cache.read_at(1, &mut [0; 2]).unwrap();
        assert_eq!(input.0.get(), 2);
        for _ in 0..4 {
            cache.read_at(PAGE as u64, &mut [0; 1]).unwrap();
        }
        assert_eq!(input.0.get(), 3);
        for n in 2..=6 {
            let mut b = [0; 2];
            cache.read_at((n * PAGE - 1) as u64, &mut b).unwrap();
            assert_eq!(b, [n as u8 - 1, n as u8]);
        }
        assert_eq!(cache.pages.lock().unwrap().len(), CAP);
        cache.read_at(cache.len(), &mut []).unwrap();
        assert!(cache.read_at(cache.len(), &mut [0]).is_err());
        assert!(cache.read_at(u64::MAX, &mut [0]).is_err());
    }
}
