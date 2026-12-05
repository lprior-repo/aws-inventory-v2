use super::{Observation, SuiteResult};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Distribution {
    pub observations: usize,
    pub minimum_ns: u64,
    pub median_ns: u64,
    pub p95_ns: Option<u64>,
    pub p99_ns: Option<u64>,
    pub maximum_ns: u64,
    pub median_absolute_deviation_ns: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Summary {
    pub batch_wall_time: Distribution,
    pub operation_latency: Option<Distribution>,
    pub total_operations: u64,
    pub total_bytes: u64,
    pub total_checks: u64,
    pub operations_per_second: u64,
    pub bytes_per_second: u64,
}

pub(super) fn distribution(values: &[u64]) -> SuiteResult<Distribution> {
    if values.is_empty() {
        return Err("cannot summarize empty observations".into());
    }
    let mut sorted = values.to_vec();
    sorted.sort_unstable();
    let median = quantile(&sorted, 50)?;
    let mut deviations: Vec<_> = sorted.iter().map(|value| value.abs_diff(median)).collect();
    deviations.sort_unstable();
    Ok(Distribution {
        observations: sorted.len(),
        minimum_ns: *sorted.first().ok_or("empty observations")?,
        median_ns: median,
        p95_ns: if sorted.len() >= 20 {
            Some(quantile(&sorted, 95)?)
        } else {
            None
        },
        p99_ns: if sorted.len() >= 100 {
            Some(quantile(&sorted, 99)?)
        } else {
            None
        },
        maximum_ns: *sorted.last().ok_or("empty observations")?,
        median_absolute_deviation_ns: quantile(&deviations, 50)?,
    })
}

/// Nearest-rank empirical quantile, no interpolation or invented tail samples.
fn quantile(sorted: &[u64], percent: usize) -> SuiteResult<u64> {
    let rank = sorted
        .len()
        .checked_mul(percent)
        .ok_or("rank overflow")?
        .div_ceil(100);
    let index = rank.checked_sub(1).ok_or("empty quantile")?;
    sorted
        .get(index)
        .copied()
        .ok_or_else(|| "quantile outside observations".into())
}

pub(super) fn summarize(samples: &[Observation]) -> SuiteResult<Summary> {
    let mut elapsed = Vec::with_capacity(samples.len());
    let mut latencies = Vec::new();
    let mut totals = [0_u64; 4];
    for sample in samples {
        sample.validate()?;
        elapsed.push(sample.elapsed_ns);
        if latencies
            .len()
            .checked_add(sample.latencies_ns.len())
            .is_none_or(|total| total > super::MAX_REQUEST_LATENCIES)
        {
            return Err("combined operation observations exceed the per-case memory budget".into());
        }
        latencies.extend_from_slice(&sample.latencies_ns);
        for (total, value) in totals.iter_mut().zip([
            sample.elapsed_ns,
            sample.operations,
            sample.bytes,
            sample.checks,
        ]) {
            *total = total
                .checked_add(value)
                .ok_or("measurement total overflow")?;
        }
    }
    let [total_ns, operations, bytes, checks] = totals;
    Ok(Summary {
        batch_wall_time: distribution(&elapsed)?,
        operation_latency: if latencies.is_empty() {
            None
        } else {
            Some(distribution(&latencies)?)
        },
        total_operations: operations,
        total_bytes: bytes,
        total_checks: checks,
        operations_per_second: rate(operations, total_ns)?,
        bytes_per_second: rate(bytes, total_ns)?,
    })
}

pub(super) fn rate(count: u64, nanos: u64) -> SuiteResult<u64> {
    let rate = u128::from(count)
        .checked_mul(1_000_000_000)
        .and_then(|value| value.checked_div(u128::from(nanos)))
        .ok_or("invalid throughput duration")?;
    Ok(u64::try_from(rate)?)
}
