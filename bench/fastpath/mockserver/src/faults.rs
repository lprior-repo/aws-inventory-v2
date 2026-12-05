//! Injected faults (throttling, denied operations, disabled regions, latency) and the request
//! counters the admin path reports.

use std::collections::{BTreeMap, HashSet};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

/// Fault settings from the command line.
#[derive(Debug, Clone, Default)]
pub struct FaultConfig {
    /// Probability in `[0, 1]` that a response is a throttling error.
    pub throttle: f64,
    /// `service:Operation` pairs answered with AccessDenied.
    pub deny: Vec<String>,
    /// Regions whose every call fails with an authentication error.
    pub disabled: Vec<String>,
    pub latency_ms: u64,
    pub jitter_ms: u64,
}

/// Fault settings with the names normalised for matching.
pub struct Faults {
    pub throttle: f64,
    deny: HashSet<String>,
    pub disabled: HashSet<String>,
    latency_ms: u64,
    jitter_ms: u64,
    rng: AtomicU64,
}

/// `route-53`, `route_53` and `route53` are one name; case does not matter.
pub fn normalise(name: &str) -> String {
    name.chars()
        .filter(|c| *c != '-' && *c != '_')
        .flat_map(char::to_lowercase)
        .collect()
}

impl Faults {
    pub fn new(cfg: &FaultConfig, seed: u64) -> Result<Self, String> {
        if !(0.0..=1.0).contains(&cfg.throttle) {
            return Err("--throttle must be between 0 and 1".into());
        }
        let mut deny = HashSet::new();
        for pair in &cfg.deny {
            let (svc, op) = pair
                .split_once(':')
                .filter(|(s, o)| !s.is_empty() && !o.is_empty())
                .ok_or_else(|| format!("--deny expects svc:Operation, got {pair:?}"))?;
            deny.insert(format!("{}:{}", normalise(svc), normalise(op)));
        }
        Ok(Self {
            throttle: cfg.throttle,
            deny,
            disabled: cfg.disabled.iter().cloned().collect(),
            latency_ms: cfg.latency_ms,
            jitter_ms: cfg.jitter_ms,
            rng: AtomicU64::new(seed | 1),
        })
    }

    /// Whether `prefix:op` is denied.
    pub fn denied(&self, prefix: &str, op: &str) -> bool {
        self.deny
            .contains(&format!("{}:{}", normalise(prefix), normalise(op)))
    }

    /// Whether this response is a throttling error.
    pub fn throttled(&self) -> bool {
        if self.throttle <= 0.0 {
            return false;
        }
        let unit = (self.next() >> 11) as f64 / (1u64 << 53) as f64;
        unit < self.throttle
    }

    /// Latency for one response: `latency_ms` plus a uniform offset in `±jitter_ms`.
    pub fn latency(&self) -> Duration {
        if self.latency_ms == 0 && self.jitter_ms == 0 {
            return Duration::ZERO;
        }
        let span = 2 * self.jitter_ms + 1;
        let offset = (self.next() % span) as i64 - self.jitter_ms as i64;
        let ms = (self.latency_ms as i64 + offset).max(0);
        Duration::from_millis(ms as u64)
    }

    /// SplitMix64 step on a shared state. Used only for fault sampling.
    fn next(&self) -> u64 {
        let mut z = self
            .rng
            .fetch_add(0x9E37_79B9_7F4A_7C15, Ordering::Relaxed)
            .wrapping_add(0x9E37_79B9_7F4A_7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

/// Request counters. Per operation, plus the fault and rejection totals.
#[derive(Default)]
pub struct Stats {
    per_op: Mutex<BTreeMap<String, u64>>,
    pub throttled: AtomicU64,
    pub denied: AtomicU64,
    pub disabled: AtomicU64,
    pub unsigned: AtomicU64,
    pub total: AtomicU64,
}

impl Stats {
    pub fn count_op(&self, label: &str) {
        self.total.fetch_add(1, Ordering::Relaxed);
        if let Ok(mut map) = self.per_op.lock() {
            *map.entry(label.to_owned()).or_insert(0) += 1;
        }
    }

    pub fn snapshot(&self) -> serde_json::Value {
        let per_op = self.per_op.lock().map(|m| m.clone()).unwrap_or_default();
        serde_json::json!({
            "total": self.total.load(Ordering::Relaxed),
            "throttled": self.throttled.load(Ordering::Relaxed),
            "denied": self.denied.load(Ordering::Relaxed),
            "disabled": self.disabled.load(Ordering::Relaxed),
            "unsigned": self.unsigned.load(Ordering::Relaxed),
            "operations": per_op,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> FaultConfig {
        FaultConfig {
            throttle: 0.0,
            deny: vec!["ec2:DescribeVolumes".into()],
            disabled: vec!["ap-south-1".into()],
            latency_ms: 50,
            jitter_ms: 20,
        }
    }

    #[test]
    fn deny_matches_names_without_case_or_separators() {
        let f = Faults::new(&cfg(), 1).unwrap();
        assert!(f.denied("ec2", "DescribeVolumes"));
        assert!(f.denied("EC2", "describe_volumes"));
        assert!(!f.denied("ec2", "DescribeSubnets"));
        assert!(
            Faults::new(
                &FaultConfig {
                    deny: vec!["nocolon".into()],
                    ..cfg()
                },
                1
            )
            .is_err()
        );
    }

    #[test]
    fn throttle_rate_follows_the_probability() {
        let f = Faults::new(
            &FaultConfig {
                throttle: 0.2,
                ..cfg()
            },
            7,
        )
        .unwrap();
        let hits = (0..20_000).filter(|_| f.throttled()).count();
        assert!((3_400..4_600).contains(&hits), "hits {hits}");
        let never = Faults::new(&cfg(), 7).unwrap();
        assert!(!(0..1000).any(|_| never.throttled()));
    }

    #[test]
    fn latency_stays_within_the_band() {
        let f = Faults::new(&cfg(), 3).unwrap();
        for _ in 0..1000 {
            let ms = f.latency().as_millis();
            assert!((30..=70).contains(&ms), "{ms}");
        }
    }

    #[test]
    fn stats_count_operations_and_totals() {
        let s = Stats::default();
        s.count_op("ec2:DescribeInstances");
        s.count_op("ec2:DescribeInstances");
        let snap = s.snapshot();
        assert_eq!(snap["total"], 2);
        assert_eq!(snap["operations"]["ec2:DescribeInstances"], 2);
    }
}
