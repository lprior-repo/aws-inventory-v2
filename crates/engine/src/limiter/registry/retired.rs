#[cfg(test)]
use super::Bucket;
use std::collections::BTreeMap;

use super::{BucketLimit, HashMap, MAX_BUCKETS, merge_observation};

#[derive(Debug, Default)]
pub(super) struct Retired {
    entries: HashMap<String, (u64, BucketLimit)>,
    order: BTreeMap<u64, String>,
    sequence: u64,
}

impl Retired {
    pub(super) fn insert(&mut self, key: &str, observation: BucketLimit) {
        let merged = match self.remove(key) {
            Some(mut prior) => {
                merge_observation(&mut prior, &observation);
                prior
            }
            None => observation,
        };
        if self.entries.len() >= MAX_BUCKETS
            && let Some((_, oldest)) = self.order.pop_first()
        {
            self.entries.remove(&oldest);
        }
        let sequence = self.sequence;
        self.sequence = self.sequence.saturating_add(1);
        self.order.insert(sequence, key.to_owned());
        self.entries.insert(key.to_owned(), (sequence, merged));
    }

    pub(super) fn remove(&mut self, key: &str) -> Option<BucketLimit> {
        let (sequence, observation) = self.entries.remove(key)?;
        self.order.remove(&sequence);
        Some(observation)
    }

    pub(super) fn snapshot(&self) -> HashMap<String, BucketLimit> {
        self.entries
            .iter()
            .map(|(key, (_, observation))| (key.clone(), observation.clone()))
            .collect()
    }

    pub(super) fn clear(&mut self) {
        self.entries.clear();
        self.order.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn observation(key: &str, requests: u64) -> BucketLimit {
        BucketLimit {
            requests,
            ..Bucket::new(None, None, None).observation(key)
        }
    }

    #[test]
    fn the_oldest_retired_bucket_is_dropped_at_capacity() {
        let mut retired = Retired::default();
        for index in 0..MAX_BUCKETS {
            let key = format!("bucket-{index}");
            retired.insert(&key, observation(&key, 1));
        }
        retired.insert("bucket-0", observation("bucket-0", 2));
        retired.insert("newest", observation("newest", 1));
        let kept = retired.snapshot();
        assert_eq!(kept.len(), MAX_BUCKETS);
        assert_eq!(retired.order.len(), MAX_BUCKETS);
        assert_eq!(kept.get("bucket-0").map(|limit| limit.requests), Some(3));
        assert!(!kept.contains_key("bucket-1"));
        assert!(kept.contains_key("newest"));
    }
}
