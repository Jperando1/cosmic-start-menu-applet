use std::collections::{HashMap, VecDeque};
use std::hash::Hash;

/// LRU cache with a byte budget. A single over-budget value is kept alone so
/// large images are not decoded again on every animation frame.
pub(crate) struct ByteLruCache<K, V> {
    entries: HashMap<K, (V, usize)>,
    order: VecDeque<K>,
    bytes: usize,
    max_bytes: usize,
    max_entries: usize,
}

impl<K, V> ByteLruCache<K, V>
where
    K: Clone + Eq + Hash,
    V: Clone,
{
    pub(crate) fn new(max_bytes: usize, max_entries: usize) -> Self {
        Self {
            entries: HashMap::new(),
            order: VecDeque::new(),
            bytes: 0,
            max_bytes,
            max_entries,
        }
    }

    pub(crate) fn get(&mut self, key: &K) -> Option<V> {
        let value = self.entries.get(key)?.0.clone();
        if let Some(index) = self.order.iter().position(|candidate| candidate == key) {
            self.order.remove(index);
        }
        self.order.push_back(key.clone());
        Some(value)
    }

    pub(crate) fn insert(&mut self, key: K, value: V, bytes: usize) {
        if self.max_entries == 0 {
            return;
        }

        if bytes > self.max_bytes {
            self.entries.clear();
            self.order.clear();
            self.bytes = bytes;
            self.order.push_back(key.clone());
            self.entries.insert(key, (value, bytes));
            return;
        }

        if let Some((_, old_bytes)) = self.entries.remove(&key) {
            self.bytes = self.bytes.saturating_sub(old_bytes);
            self.order.retain(|candidate| candidate != &key);
        }

        while self.entries.len() >= self.max_entries
            || self.bytes.saturating_add(bytes) > self.max_bytes
        {
            let Some(oldest) = self.order.pop_front() else {
                break;
            };
            if let Some((_, old_bytes)) = self.entries.remove(&oldest) {
                self.bytes = self.bytes.saturating_sub(old_bytes);
            }
        }

        self.bytes += bytes;
        self.order.push_back(key.clone());
        self.entries.insert(key, (value, bytes));
    }
}

#[cfg(test)]
mod tests {
    use super::ByteLruCache;

    #[test]
    fn cache_evicts_least_recently_used_entries_to_stay_within_budget() {
        let mut cache = ByteLruCache::new(5, 3);
        cache.insert("first", 1, 2);
        cache.insert("second", 2, 2);
        assert_eq!(cache.get(&"first"), Some(1));

        cache.insert("third", 3, 2);

        assert_eq!(cache.get(&"first"), Some(1));
        assert_eq!(cache.get(&"second"), None);
        assert_eq!(cache.get(&"third"), Some(3));
    }

    #[test]
    fn cache_keeps_one_oversized_entry_without_retaining_older_entries() {
        let mut cache = ByteLruCache::new(4, 2);
        cache.insert("small", 0, 2);
        cache.insert("large", 1, 5);

        assert_eq!(cache.get(&"small"), None);
        assert_eq!(cache.get(&"large"), Some(1));
    }

    #[test]
    fn cache_counts_negative_results_toward_entry_limit() {
        let mut cache = ByteLruCache::new(4, 1);
        cache.insert("missing", None::<u8>, 0);
        cache.insert("present", Some(1), 1);

        assert_eq!(cache.get(&"missing"), None);
        assert_eq!(cache.get(&"present"), Some(Some(1)));
    }
}
