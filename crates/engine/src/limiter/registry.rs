use std::collections::BinaryHeap;

use super::*;
use tokio::sync::OwnedSemaphorePermit;

mod retention;

const EVICT_BATCH: usize = 1_024;

#[derive(Debug, Default)]
pub(super) struct Registry {
    buckets: HashMap<String, Arc<Bucket>>,
    learned: HashMap<String, usize>,
    retired: HashMap<String, BucketLimit>,
    budget: Option<QuotaBudget>,
    retained: Option<OwnedSemaphorePermit>,
}

#[derive(Clone, Copy, Debug, Default)]
struct Evicted {
    buckets: usize,
}

impl ApiExecutor {
    /// One snapshot for root prioritization, without adding buckets or holding
    /// locks while building work. Actual requests always recheck admission.
    pub fn cooling_buckets(&self) -> Result<std::collections::HashSet<String>, ApiError> {
        let registry = self
            .registry
            .lock()
            .map_err(|_| ApiError::Permanent("bucket registry poisoned".into()))?;
        let now = Instant::now();
        let mut cooling = std::collections::HashSet::new();
        for (key, bucket) in &registry.buckets {
            if !bucket.cooldown_elapsed(now) {
                cooling.try_reserve(1).map_err(|_| {
                    ApiError::Exhausted("cooldown snapshot allocation failed".into())
                })?;
                cooling.insert(key.clone());
            }
        }
        Ok(cooling)
    }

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
        let bucket = registry.create(key)?;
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
        Ok(())
    }
}

impl Registry {
    pub(super) fn active(&self) -> usize {
        self.buckets.len()
    }

    pub(super) fn observations(&self) -> Vec<BucketLimit> {
        let mut observations = self.retired.clone();
        self.buckets.iter().for_each(|(key, bucket)| {
            let current = bucket.observation(key);
            observations
                .entry(key.clone())
                .and_modify(|retired| merge_observation(retired, &current))
                .or_insert(current);
        });
        let mut observations = observations.into_values().collect::<Vec<_>>();
        observations.sort_by(|left, right| left.bucket.cmp(&right.bucket));
        observations
    }

    fn create(&mut self, key: &str) -> Result<Arc<Bucket>, ApiError> {
        let retained = self.reserve_key(key)?;
        self.buckets
            .try_reserve(1)
            .map_err(|_| ApiError::Exhausted("bucket registry allocation failed".into()))?;
        let prior = self.retired.remove(key);
        let target = self.learned.remove(key).or_else(|| {
            prior
                .as_ref()
                .and_then(|observation| observation.concurrency_target)
                .and_then(|target| usize::try_from(target).ok())
        });
        let bucket = Arc::new(Bucket::new(target, prior));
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
        let Some((key, bucket)) = self.buckets.remove_entry(key) else {
            return Ok(evicted);
        };
        let observation = bucket.observation(&key);
        let target = bucket.concurrency.target();
        drop(bucket);
        self.retired
            .entry(key.clone())
            .and_modify(|retired| merge_observation(retired, &observation))
            .or_insert(observation);
        if let Some(target) = target {
            self.learned.insert(key, target);
        } else {
            self.release_key()?;
        }
        Ok(Evicted {
            buckets: evicted.buckets.saturating_add(1),
        })
    }
}

fn merge_observation(retired: &mut BucketLimit, current: &BucketLimit) {
    retired.longest_retry_chain_ms = retired
        .longest_retry_chain_ms
        .max(current.longest_retry_chain_ms);
    retired.cooldown_remaining_ms = current.cooldown_remaining_ms;
    retired.requests = retired.requests.saturating_add(current.requests);
    retired.throttles = retired.throttles.saturating_add(current.throttles);
    retired.peak_in_flight = retired.peak_in_flight.max(current.peak_in_flight);
    if retired.in_flight_at_first_throttle.is_none() {
        retired.in_flight_at_first_throttle = current.in_flight_at_first_throttle;
    }
    if current.concurrency_target.is_some() {
        retired.concurrency_target = current.concurrency_target;
    }
}
