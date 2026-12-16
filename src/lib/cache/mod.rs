use std::collections::{HashMap, VecDeque};
use std::hash::Hash;

pub struct ByteCache<K, V> {
    budget: usize,
    used: usize,
    entries: HashMap<K, (V, usize)>,
    order: VecDeque<K>,
}
impl<K: Clone + Eq + Hash, V: Clone> ByteCache<K, V> {
    pub fn new(budget: usize) -> Self {
        Self {
            budget,
            used: 0,
            entries: HashMap::new(),
            order: VecDeque::new(),
        }
    }
    pub fn get(&mut self, key: &K) -> Option<V> {
        let value = self.entries.get(key)?.0.clone();
        self.order.retain(|k| k != key);
        self.order.push_back(key.clone());
        Some(value)
    }
    pub fn get_most_recent_matching(&mut self, matches: impl Fn(&K) -> bool) -> Option<V> {
        let key = self.order.iter().rev().find(|key| matches(key))?.clone();
        self.get(&key)
    }

    pub fn insert(&mut self, key: K, value: V, bytes: usize) -> Vec<V> {
        let mut evicted = Vec::new();
        if let Some((value, old)) = self.entries.remove(&key) {
            self.used -= old;
            evicted.push(value);
        }
        self.order.retain(|k| k != &key);
        if bytes > self.budget {
            return evicted;
        }
        while self.used + bytes > self.budget {
            if let Some(oldest) = self.order.pop_front() {
                if let Some((value, old)) = self.entries.remove(&oldest) {
                    self.used -= old;
                    evicted.push(value);
                }
            } else {
                break;
            }
        }
        self.used += bytes;
        self.entries.insert(key.clone(), (value, bytes));
        self.order.push_back(key);
        evicted
    }
    pub fn clear(&mut self) -> Vec<V> {
        let values = self.entries.drain().map(|(_, (v, _))| v).collect();
        self.order.clear();
        self.used = 0;
        values
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn evicts_lru_by_bytes_and_clears() {
        let mut cache = ByteCache::new(10);
        cache.insert((0, 1, 600), "one", 4);
        cache.insert((0, 2, 600), "two", 4);
        assert_eq!(cache.get(&(0, 1, 600)), Some("one"));
        cache.insert((0, 3, 600), "three", 4);
        assert!(cache.get(&(0, 2, 600)).is_none());
        assert!(cache.get(&(1, 1, 600)).is_none());
        cache.insert((0, 4, 600), "oversize", 11);
        assert!(cache.get(&(0, 4, 600)).is_none());
        cache.clear();
        assert_eq!(cache.used, 0);
    }
}
