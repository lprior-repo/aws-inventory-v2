//! Memoized responses. The first request for an (operation, scope, page) builds its reply;
//! every later request gets the same bytes without synthesis. Errors are never stored, and
//! faults are decided per request before the cache is consulted, so they never hit it.
//!
//! The key holds everything the synthesized reply depends on, apart from the configuration
//! (seed, page cap, models), which is fixed for the life of the process.

use crate::catalog::{Page, Scope};
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, PoisonError, RwLock};

/// Independent locks, so concurrent requests for different pages rarely contend.
const SHARDS: usize = 64;

/// What one response is a function of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Key {
    /// Index of the operation in the catalog.
    pub op: usize,
    pub scope: Scope,
    pub page: Page,
}

/// Memoized values by key. The server keeps one for synthesized pages and one for their
/// encoded forms (gzip, chunked framing).
pub struct Cache<K, V> {
    shards: Vec<RwLock<HashMap<K, Arc<V>>>>,
    hits: AtomicU64,
    misses: AtomicU64,
}

impl<K, V> Default for Cache<K, V>
where
    K: Hash + Eq + Copy,
{
    fn default() -> Self {
        Self::new()
    }
}

impl<K, V> Cache<K, V>
where
    K: Hash + Eq + Copy,
{
    pub fn new() -> Self {
        Self {
            shards: (0..SHARDS).map(|_| RwLock::new(HashMap::new())).collect(),
            hits: AtomicU64::new(0),
            misses: AtomicU64::new(0),
        }
    }

    /// The stored reply for `key`, or `build`'s reply stored under it. A failed build stores
    /// nothing. If two callers race on one key, both build (the output is the same) and the
    /// first insert wins.
    pub fn get_or_build<E>(
        &self,
        key: K,
        build: impl FnOnce() -> Result<V, E>,
    ) -> Result<Arc<V>, E> {
        let shard = self.shard(&key);
        if let Some(hit) = shard
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&key)
        {
            self.hits.fetch_add(1, Ordering::Relaxed);
            return Ok(hit.clone());
        }
        let built = Arc::new(build()?);
        self.misses.fetch_add(1, Ordering::Relaxed);
        let mut map = shard.write().unwrap_or_else(PoisonError::into_inner);
        Ok(map.entry(key).or_insert(built).clone())
    }

    /// Lookups answered from the cache.
    pub fn hits(&self) -> u64 {
        self.hits.load(Ordering::Relaxed)
    }

    /// Lookups that built a reply.
    pub fn misses(&self) -> u64 {
        self.misses.load(Ordering::Relaxed)
    }

    /// Replies stored.
    pub fn len(&self) -> usize {
        self.shards
            .iter()
            .map(|s| s.read().unwrap_or_else(PoisonError::into_inner).len())
            .sum()
    }

    /// Stored bytes, as `size` measures each value, for the warm-up report.
    pub fn bytes(&self, size: impl Fn(&V) -> u64) -> u64 {
        self.shards
            .iter()
            .map(|s| {
                s.read()
                    .unwrap_or_else(PoisonError::into_inner)
                    .values()
                    .map(|v| size(v))
                    .sum::<u64>()
            })
            .sum()
    }

    fn shard(&self, key: &K) -> &RwLock<HashMap<K, Arc<V>>> {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        key.hash(&mut hasher);
        &self.shards[(hasher.finish() as usize) % SHARDS]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(index: u64) -> Key {
        Key {
            op: 3,
            scope: Scope::Region(1),
            page: Page {
                index,
                pages: 4,
                items: 10,
            },
        }
    }

    fn reply(text: &str) -> Vec<u8> {
        text.as_bytes().to_vec()
    }

    #[test]
    fn second_lookup_is_a_hit_and_builds_nothing() {
        let cache: Cache<Key, Vec<u8>> = Cache::new();
        let first = cache
            .get_or_build(key(0), || Ok::<_, String>(reply("one")))
            .unwrap();
        let second = cache
            .get_or_build(key(0), || Err::<Vec<u8>, _>("built again".to_owned()))
            .unwrap();
        assert!(Arc::ptr_eq(&first, &second));
        assert_eq!((cache.misses(), cache.hits()), (1, 1));
        assert_eq!(cache.len(), 1);
    }

    #[test]
    fn failed_builds_are_not_stored() {
        let cache: Cache<Key, Vec<u8>> = Cache::new();
        assert!(
            cache
                .get_or_build(key(1), || Err::<Vec<u8>, _>("boom".to_owned()))
                .is_err()
        );
        assert_eq!(cache.len(), 0);
        let ok = cache
            .get_or_build(key(1), || Ok::<_, String>(reply("two")))
            .unwrap();
        assert_eq!(*ok, b"two".to_vec());
        assert_eq!(cache.bytes(|v| v.len() as u64), 3);
    }

    #[test]
    fn keys_differ_by_page_and_scope() {
        let cache: Cache<Key, Vec<u8>> = Cache::new();
        let mut other = key(0);
        other.scope = Scope::Global;
        cache
            .get_or_build(key(0), || Ok::<_, String>(reply("a")))
            .unwrap();
        cache
            .get_or_build(other, || Ok::<_, String>(reply("b")))
            .unwrap();
        cache
            .get_or_build(key(2), || Ok::<_, String>(reply("c")))
            .unwrap();
        assert_eq!(cache.len(), 3);
        assert_eq!(cache.misses(), 3);
    }
}
