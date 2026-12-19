use std::{
    collections::BTreeMap,
    sync::{
        RwLock, RwLockReadGuard, RwLockWriteGuard,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

const LOG_BUCKETS: usize = 64;
const TOP_SERVICES: usize = 20;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LatencySummary {
    pub samples: u64,
    pub p50_ns: u64,
    pub p99_ns: u64,
    pub p999_ns: u64,
    pub max_ns: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ServiceLatencySummary {
    pub service: Box<str>,
    pub samples: u64,
    pub max_ns: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ApiLatencySummary {
    pub overall: LatencySummary,
    pub top_services_by_max: Vec<ServiceLatencySummary>,
}

#[derive(Debug)]
pub(super) struct Histogram {
    buckets: [AtomicU64; LOG_BUCKETS],
    samples: AtomicU64,
    max_ns: AtomicU64,
}

impl Default for Histogram {
    fn default() -> Self {
        Self {
            buckets: std::array::from_fn(|_| AtomicU64::new(0)),
            samples: AtomicU64::new(0),
            max_ns: AtomicU64::new(0),
        }
    }
}

impl Histogram {
    pub(super) fn record(&self, elapsed: Duration) {
        let nanos = duration_ns(elapsed);
        let bucket = bucket_index(nanos);
        if let Some(bucket_counter) = self.buckets.get(bucket) {
            add(bucket_counter, 1);
        }
        add(&self.samples, 1);
        self.max_ns.fetch_max(nanos, Ordering::Relaxed);
    }

    pub(super) fn bucket_counts(&self) -> [u64; LOG_BUCKETS] {
        std::array::from_fn(|index| {
            self.buckets
                .get(index)
                .map_or(0, |bucket| bucket.load(Ordering::Relaxed))
        })
    }

    pub(super) fn summary(&self) -> LatencySummary {
        let samples = self.samples.load(Ordering::Relaxed);
        LatencySummary {
            samples,
            p50_ns: self.percentile(samples, 50, 100),
            p99_ns: self.percentile(samples, 99, 100),
            p999_ns: self.percentile(samples, 999, 1_000),
            max_ns: self.max_ns.load(Ordering::Relaxed),
        }
    }

    fn percentile(&self, samples: u64, numerator: u64, denominator: u64) -> u64 {
        if samples == 0 {
            return 0;
        }
        let rank = samples
            .saturating_mul(numerator)
            .saturating_add(denominator.saturating_sub(1));
        let rank = rank.checked_div(denominator).map_or(u64::MAX, preserve);
        let mut seen = 0_u64;
        self.buckets
            .iter()
            .enumerate()
            .find_map(|(index, bucket)| {
                seen = seen.saturating_add(bucket.load(Ordering::Relaxed));
                (seen >= rank).then(|| bucket_upper_bound(index))
            })
            .map_or(u64::MAX, preserve)
    }
}

#[derive(Default)]
pub(super) struct ApiLatencyMetrics {
    overall: Histogram,
    services: RwLock<BTreeMap<Box<str>, Histogram>>,
}

impl ApiLatencyMetrics {
    pub(super) fn register_services<'a>(&self, services: impl IntoIterator<Item = &'a str>) {
        let mut registered = self.write_services();
        services.into_iter().for_each(|service| {
            if !registered.contains_key(service) {
                registered.insert(service.into(), Histogram::default());
            }
        });
    }
    pub(super) fn record(&self, service: &str, elapsed: Duration) {
        self.overall.record(elapsed);
        if let Some(histogram) = self.read_services().get(service) {
            histogram.record(elapsed);
        }
    }

    pub(super) fn summary(&self) -> ApiLatencySummary {
        let mut services = self
            .read_services()
            .iter()
            .map(|(service, histogram)| {
                let summary = histogram.summary();
                ServiceLatencySummary {
                    service: service.clone(),
                    samples: summary.samples,
                    max_ns: summary.max_ns,
                }
            })
            .filter(|service| service.samples != 0)
            .collect::<Vec<_>>();
        services.sort_unstable_by(|left, right| {
            right
                .max_ns
                .cmp(&left.max_ns)
                .then_with(|| left.service.cmp(&right.service))
        });
        services.truncate(TOP_SERVICES);
        ApiLatencySummary {
            overall: self.overall.summary(),
            top_services_by_max: services,
        }
    }
    fn read_services(&self) -> RwLockReadGuard<'_, BTreeMap<Box<str>, Histogram>> {
        match self.services.read() {
            Ok(services) => services,
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    fn write_services(&self) -> RwLockWriteGuard<'_, BTreeMap<Box<str>, Histogram>> {
        match self.services.write() {
            Ok(services) => services,
            Err(poisoned) => poisoned.into_inner(),
        }
    }
}

fn bucket_index(nanos: u64) -> usize {
    match usize::try_from(63_u32.saturating_sub(nanos.leading_zeros())) {
        Ok(index) => index,
        Err(_) => LOG_BUCKETS.saturating_sub(1),
    }
}

/// Whole nanoseconds in `elapsed`, saturating at `u64::MAX` (~584 years).
pub fn duration_ns(elapsed: Duration) -> u64 {
    u64::try_from(elapsed.as_nanos()).map_or(u64::MAX, preserve)
}

fn preserve<T>(value: T) -> T {
    value
}

fn bucket_upper_bound(bucket: usize) -> u64 {
    if bucket >= LOG_BUCKETS.saturating_sub(1) {
        return u64::MAX;
    }
    let shift = u32::try_from(bucket.saturating_add(1)).map_or(63, preserve);
    match 1_u64.checked_shl(shift) {
        Some(upper_bound) => upper_bound.saturating_sub(1),
        None => u64::MAX,
    }
}

fn add(counter: &AtomicU64, amount: u64) {
    counter.update(Ordering::Relaxed, Ordering::Relaxed, |value| {
        value.saturating_add(amount)
    });
}

#[cfg(test)]
mod tests {
    use super::{ApiLatencyMetrics, Histogram, bucket_index};
    use std::time::Duration;

    #[test]
    fn given_log_boundaries_when_bucketed_then_each_latency_uses_its_log2_bin() {
        assert_eq!(bucket_index(0), 0);
        assert_eq!(bucket_index(1), 0);
        assert_eq!(bucket_index(2), 1);
        assert_eq!(bucket_index(3), 1);
        assert_eq!(bucket_index(4), 2);
        assert_eq!(bucket_index(u64::MAX), 63);
    }

    #[test]
    fn given_latency_samples_when_summarized_then_percentiles_and_exact_max_are_reported() {
        let histogram = Histogram::default();
        [1, 2, 3, 4, 8, 16]
            .into_iter()
            .for_each(|nanos| histogram.record(Duration::from_nanos(nanos)));

        let summary = histogram.summary();
        assert_eq!(summary.samples, 6);
        assert_eq!(summary.p50_ns, 3);
        assert_eq!(summary.p99_ns, 31);
        assert_eq!(summary.p999_ns, 31);
        assert_eq!(summary.max_ns, 16);
    }

    #[test]
    fn given_service_samples_when_summarized_then_top_services_sort_by_max_with_ties_stable() {
        let metrics = ApiLatencyMetrics::default();
        metrics.register_services(["zeta", "alpha"]);
        metrics.record("zeta", Duration::from_nanos(8));
        metrics.record("alpha", Duration::from_nanos(8));
        metrics.record("alpha", Duration::from_nanos(4));

        let summary = metrics.summary();
        let service_names = summary
            .top_services_by_max
            .iter()
            .map(|service| service.service.as_ref())
            .collect::<Vec<_>>();
        assert_eq!(summary.overall.samples, 3);
        assert_eq!(service_names, ["alpha", "zeta"]);
        assert_eq!(
            summary
                .top_services_by_max
                .iter()
                .find(|service| service.service.as_ref() == "alpha")
                .map(|service| service.samples),
            Some(2)
        );
    }

    #[test]
    fn given_many_services_when_summarized_then_only_twenty_largest_maxima_are_kept() {
        let metrics = ApiLatencyMetrics::default();
        let services = (0_u64..25)
            .map(|index| format!("service-{index:02}"))
            .collect::<Vec<_>>();
        metrics.register_services(services.iter().map(String::as_str));
        services
            .iter()
            .zip(1_u64..=25)
            .for_each(|(service, nanos)| {
                metrics.record(service, Duration::from_nanos(nanos));
            });

        let summary = metrics.summary();
        assert_eq!(summary.top_services_by_max.len(), 20);
        assert_eq!(
            summary
                .top_services_by_max
                .first()
                .map(|service| service.service.as_ref()),
            Some("service-24")
        );
    }
}
