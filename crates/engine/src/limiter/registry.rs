#[cfg(test)]
use super::Duration;
use std::collections::BinaryHeap;

use super::{
    AdaptiveConcurrency, ApiError, ApiExecutor, Arc, Bucket, BucketLimit, HashMap, Instant,
    MAX_BUCKETS, QuotaBudget, ServiceWindowLimit, validate_key,
};
use tokio::sync::OwnedSemaphorePermit;

mod retention;
mod retired;

use retired::Retired;

const EVICT_BATCH: usize = 1_024;

#[derive(Debug, Default)]
pub(super) struct Registry {
    buckets: HashMap<String, Arc<Bucket>>,
    service_windows: HashMap<String, Arc<AdaptiveConcurrency>>,
    learned: HashMap<String, usize>,
    retired: Retired,
    budget: Option<QuotaBudget>,
    retained: Option<OwnedSemaphorePermit>,
}

#[derive(Clone, Copy, Debug, Default)]
struct Evicted {
    buckets: usize,
}

impl ApiExecutor {
    pub fn service_window(&self, service: &str) -> Option<ServiceWindowLimit> {
        let registry = self.registry.lock().ok()?;
        let window = registry.service_windows.get(service)?;
        Some(ServiceWindowLimit {
            concurrency_target: window.target()?,
            in_flight: window.in_flight(),
        })
    }

    pub fn cooling_buckets(&self) -> Result<std::collections::HashSet<String>, ApiError> {
        let registry = self
            .registry
            .lock()
            .map_err(|_| ApiError::Permanent("bucket registry poisoned".into()))?;
        let now = Instant::now();
        registry
            .buckets
            .iter()
            .filter(|(_, bucket)| !bucket.cooldown_elapsed(now))
            .try_fold(std::collections::HashSet::new(), |mut cooling, (key, _)| {
                cooling.try_reserve(1).map_err(|_| {
                    ApiError::Exhausted("cooldown snapshot allocation failed".into())
                })?;
                cooling.insert(key.clone());
                Ok(cooling)
            })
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
        let mut observations = self.retired.snapshot();
        self.buckets.iter().for_each(|(key, bucket)| {
            let current = bucket.observation(key);
            observations
                .entry(key.clone())
                .and_modify(|retired| merge_observation(retired, &current))
                .or_insert(current);
        });
        let mut collected_observations = observations.into_values().collect::<Vec<_>>();
        collected_observations.sort_by(|left, right| left.bucket.cmp(&right.bucket));
        collected_observations
    }

    fn create(&mut self, key: &str) -> Result<Arc<Bucket>, ApiError> {
        let retained = self.reserve_key(key)?;
        self.buckets
            .try_reserve(1)
            .map_err(|_| ApiError::Exhausted("bucket registry allocation failed".into()))?;
        if self.buckets.contains_key(key) {
            return Err(ApiError::Permanent("duplicate bucket registration".into()));
        }
        let service_concurrency = match service_key(key) {
            Some(service) => Some(self.shared_window(service)?),
            None => None,
        };
        let prior = self.retired.remove(key);
        let target = self.learned.remove(key).or_else(|| {
            prior
                .as_ref()
                .and_then(|observation| observation.concurrency_target)
                .and_then(|target| usize::try_from(target).ok())
        });
        let bucket = Arc::new(Bucket::new(target, prior, service_concurrency));
        self.buckets.insert(key.to_owned(), Arc::clone(&bucket));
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
            consider_idle(&mut oldest, &(idle.last_used, key.as_str()), EVICT_BATCH);
        }
        let keys = oldest
            .into_iter()
            .map(|(_, key)| key.to_owned())
            .collect::<Vec<_>>();
        keys.iter()
            .try_fold(Evicted::default(), |evicted, key| self.remove(evicted, key))
    }

    fn remove(&mut self, evicted: Evicted, key: &str) -> Result<Evicted, ApiError> {
        let Some((present_key, bucket)) = self.buckets.remove_entry(key) else {
            return Ok(evicted);
        };
        let observation = bucket.observation(&present_key);
        let target = bucket.concurrency.target();
        let service_key = service_key(&present_key);
        drop(bucket);
        if let Some(service) = service_key
            && self
                .service_windows
                .get(service)
                .is_some_and(|window| Arc::strong_count(window) == 1)
        {
            self.service_windows.remove(service);
        }
        self.retired.insert(&present_key, observation);
        if let Some(present_target) = target {
            self.learned.insert(present_key, present_target);
        } else {
            self.release_key()?;
        }
        Ok(Evicted {
            buckets: evicted.buckets.saturating_add(1),
        })
    }
}

impl Registry {
    fn shared_window(&mut self, service: &str) -> Result<Arc<AdaptiveConcurrency>, ApiError> {
        if let Some(window) = self.service_windows.get(service) {
            return Ok(Arc::clone(window));
        }
        self.service_windows
            .try_reserve(1)
            .map_err(|_| ApiError::Exhausted("service window allocation failed".into()))?;
        let window = Arc::new(AdaptiveConcurrency::service_window());
        self.service_windows
            .insert(service.to_owned(), Arc::clone(&window));
        Ok(window)
    }
}

fn service_key(key: &str) -> Option<&str> {
    let mut slashes = key.match_indices('/').map(|(index, _)| index);
    slashes.nth(1)?;
    slashes.next().map_or(Some(key), |end| key.get(..end))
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

fn consider_idle<'a>(
    oldest: &mut BinaryHeap<(Option<Instant>, &'a str)>,
    candidate: &(Option<Instant>, &'a str),
    limit: usize,
) {
    if oldest.len() < limit {
        oldest.push(*candidate);
    } else if let Some(mut newest) = oldest.peek_mut()
        && *candidate < *newest
    {
        *newest = *candidate;
    }
}

#[cfg(test)]
mod quota_core {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn eviction_matches_sorted_prefix(times in prop::collection::vec(prop::option::of(0..8u64), 0..64), limit in 0..32usize) {
            let now = Instant::now();
            let keys: Vec<_> = (0..times.len()).map(|i| i.to_string()).collect();
            let mut expected = Vec::new();
            let mut heap = BinaryHeap::new();
            for (time, key) in times.into_iter().zip(&keys) {
                let entry = (time.and_then(|ms| now.checked_add(Duration::from_millis(ms))), key.as_str());
                consider_idle(&mut heap, &entry, limit);
                expected.push(entry);
            }
            expected.sort_unstable();
            expected.truncate(limit);
            prop_assert_eq!(heap.into_sorted_vec(), expected);
        }
    }
}
