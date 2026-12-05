//! Results per sentence, so only new or edited sentences reach the model.
//! The key carries the prompt version and the model: changing either starts
//! fresh on its own.

use sha2::{Digest, Sha256};
use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;

/// A sentence's edits as (byte range in the sentence, original, replacement, kind).
pub type Cached = Vec<super::diff::Edit>;

const CAPACITY: usize = 2000;

#[derive(Default)]
pub struct Cache {
    inner: Mutex<(HashMap<[u8; 32], Cached>, VecDeque<[u8; 32]>)>,
}

pub fn key(parts: &[&str]) -> [u8; 32] {
    let mut h = Sha256::new();
    for p in parts {
        h.update(p.as_bytes());
        h.update([0u8]);
    }
    h.finalize().into()
}

impl Cache {
    pub fn get(&self, k: &[u8; 32]) -> Option<Cached> {
        self.inner.lock().unwrap().0.get(k).cloned()
    }

    pub fn put(&self, k: [u8; 32], v: Cached) {
        let mut g = self.inner.lock().unwrap();
        if g.0.insert(k, v).is_none() {
            g.1.push_back(k);
        }
        while g.1.len() > CAPACITY {
            if let Some(old) = g.1.pop_front() {
                g.0.remove(&old);
            }
        }
    }

    pub fn len(&self) -> usize {
        self.inner.lock().unwrap().0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn clear(&self) {
        let mut g = self.inner.lock().unwrap();
        g.0.clear();
        g.1.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_depend_on_every_part() {
        assert_ne!(key(&["a", "b"]), key(&["ab", ""]));
        let c = Cache::default();
        c.put(key(&["x"]), vec![]);
        assert_eq!(c.get(&key(&["x"])), Some(vec![]));
        assert!(c.get(&key(&["y"])).is_none());
    }
}
