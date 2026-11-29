use std::collections::BinaryHeap;

use super::*;
use tokio::sync::OwnedSemaphorePermit;

mod retention;

const EVICT_BATCH: usize = 1_024;

#[derive(Debug, Default)]
pub(super) struct Registry {
    buckets: HashMap<String, Arc<Bucket>>,
    learned: HashMap<String, AdaptiveRate>,
    budget: Option<QuotaBudget>,
    retained: Option<OwnedSemaphorePermit>,
}

#[derive(Clone, Copy, Debug, Default)]
struct Evicted {
    buckets: usize,
    forgotten_rates: usize,
}

impl ApiExecutor {
    pub(super) fn bucket(&self, key: &str) -> Result<Arc<Bucket>, ApiError> {
        validate_key(key)?;
        let mut registry = self
            .registry
            .lock()
            .map_err(|_| ApiError::Permanent("bucket registry poisoned".into()))?;
        if let Some(bucket) = registry.buckets.get(key) {
            return Ok(Arc::clone(bucket));
        }
        if registry.buckets.len() == MAX_BUCKETS {
            self.make_room(&mut registry)?;
        }
        let limits = self
            .policies
            .get(key)
            .copied()
            .unwrap_or(self.default_limits);
        let bucket = registry.create(key, limits)?;
        self.counters.record_registry(&registry);
        Ok(bucket)
    }

    fn make_room(&self, registry: &mut Registry) -> Result<(), ApiError> {
        let evicted = registry.evict(Instant::now())?;
        if evicted.buckets == 0 {
            return Err(ApiError::Exhausted(
                "bucket registry capacity reached".into(),
            ));
        }
        self.counters.record_evicted(evicted.buckets);
        if evicted.forgotten_rates != 0 {
            tracing::warn!(
                forgotten_rates = evicted.forgotten_rates,
                "learned-rate map is full; evicted buckets restart at their policy rate"
            );
        }
        Ok(())
    }

    pub fn bucket_rates(&self) -> Vec<(String, u32, u64)> {
        self.registry
            .lock()
            .map_or_else(|_| Vec::new(), |registry| registry.rates())
    }
}

impl Registry {
    pub(super) fn active(&self) -> usize {
        self.buckets.len()
    }

    pub(super) fn learned(&self) -> usize {
        self.learned.len()
    }

    fn rates(&self) -> Vec<(String, u32, u64)> {
        let live = self
            .buckets
            .iter()
            .filter_map(|(key, bucket)| Some((key, bucket.rate()?)));
        let evicted = self.learned.iter().map(|(key, rate)| (key, *rate));
        live.chain(evicted)
            .filter_map(|(key, rate)| {
                let (rps, samples) = rate.seeking()?;
                Some((key.clone(), rps, samples))
            })
            .collect()
    }

    fn create(&mut self, key: &str, limits: ValidatedLimits) -> Result<Arc<Bucket>, ApiError> {
        let retained = self.reserve_key(key)?;
        self.buckets
            .try_reserve(1)
            .map_err(|_| ApiError::Exhausted("bucket registry allocation failed".into()))?;
        let rate = self.learned.remove(key).unwrap_or(limits.rate);
        let bucket = Arc::new(Bucket::new(ValidatedLimits { rate, ..limits }));
        if self
            .buckets
            .insert(key.to_owned(), Arc::clone(&bucket))
            .is_some()
        {
            return Err(ApiError::Permanent("duplicate bucket registration".into()));
        }
        self.retain_key(retained);
        Ok(bucket)
    }

    fn evict(&mut self, now: Instant) -> Result<Evicted, ApiError> {
        let mut oldest = BinaryHeap::new();
        oldest
            .try_reserve_exact(EVICT_BATCH)
            .map_err(|_| ApiError::Exhausted("bucket eviction allocation failed".into()))?;
        for (key, bucket) in &self.buckets {
            if Arc::strong_count(bucket) != 1 {
                continue;
            }
            let Some(idle) = bucket.idle(now) else {
                continue;
            };
            let candidate = (idle.last_used, key.as_str());
            if oldest.len() < EVICT_BATCH {
                oldest.push(candidate);
            } else if let Some(mut newest) = oldest.peek_mut()
                && candidate < *newest
            {
                *newest = candidate;
            }
        }
        let keys = oldest
            .into_iter()
            .map(|(_, key)| key.to_owned())
            .collect::<Vec<_>>();
        keys.iter()
            .try_fold(Evicted::default(), |evicted, key| self.remove(evicted, key))
    }

    fn remove(&mut self, evicted: Evicted, key: &str) -> Result<Evicted, ApiError> {
        let rate = self
            .buckets
            .get(key)
            .and_then(|bucket| bucket.learned_rate());
        let preserve_rate = rate.is_some()
            && self.learned.len() < MAX_LEARNED_RATES
            && self.learned.try_reserve(1).is_ok();
        if rate.is_some() && !preserve_rate && self.budget.is_some() {
            // A retained registry fails admission instead of forgetting its
            // learned policy when both bounded maps are full.
            return Ok(evicted);
        }
        let Some((key, bucket)) = self.buckets.remove_entry(key) else {
            return Ok(evicted);
        };
        drop(bucket);
        let buckets = evicted.buckets.saturating_add(1);
        if let Some(rate) = rate.filter(|_| preserve_rate) {
            self.learned.insert(key, rate);
            return Ok(Evicted { buckets, ..evicted });
        }
        self.release_key()?;
        Ok(Evicted {
            buckets,
            forgotten_rates: evicted
                .forgotten_rates
                .saturating_add(usize::from(rate.is_some())),
        })
    }
}
