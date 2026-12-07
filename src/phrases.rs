//! Choosing one of several phrasings of a message without repeating the
//! ones used recently, so the coach doesn't sound like a broken record.

use crate::engine::Rng;
use std::collections::{HashMap, VecDeque};

pub struct Picker {
    rng: Rng,
    /// For each kind of message, the variants used most recently.
    recent: HashMap<&'static str, VecDeque<usize>>,
}

impl Picker {
    pub fn new(seed: u64) -> Self {
        Picker { rng: Rng::new(seed), recent: HashMap::new() }
    }

    /// Picks one of `options` (the phrasings of the message `key`) at
    /// random, but not one of the last two thirds used for that key.
    pub fn pick(&mut self, key: &'static str, mut options: Vec<String>) -> String {
        let n = options.len();
        if n == 0 {
            return String::new();
        }
        let memory = self.recent.entry(key).or_default();
        let fresh: Vec<usize> = (0..n).filter(|i| !memory.contains(i)).collect();
        let i = if fresh.is_empty() { self.rng.below(n) } else { fresh[self.rng.below(fresh.len())] };
        memory.push_back(i);
        while memory.len() > n * 2 / 3 {
            memory.pop_front();
        }
        options.swap_remove(i)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn avoids_recent_variants() {
        let mut p = Picker::new(1);
        let options = || (0..9).map(|i| i.to_string()).collect::<Vec<_>>();
        let picks: Vec<String> = (0..6).map(|_| p.pick("k", options())).collect();
        let mut unique = picks.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), 6, "no repeats within the memory window: {picks:?}");
    }
}
