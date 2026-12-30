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
    let observations = sorted.len();
    let minimum_ns = *sorted.first().ok_or("empty observations")?;
    let maximum_ns = *sorted.last().ok_or("empty observations")?;
    let p95_ns = if observations >= 20 {
        Some(quantile(&sorted, 95)?)
    } else {
        None
    };
    let p99_ns = if observations >= 100 {
        Some(quantile(&sorted, 99)?)
    } else {
        None
    };
    for value in &mut sorted {
        *value = value.abs_diff(median);
    }
    sorted.sort_unstable();
    Ok(Distribution {
        observations,
        minimum_ns,
        median_ns: median,
        p95_ns,
        p99_ns,
        maximum_ns,
        median_absolute_deviation_ns: quantile(&sorted, 50)?,
    })
}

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

#[cfg(test)]
mod tests {
    use super::{Distribution, distribution};

    fn reference_distribution(values: &[u64]) -> Option<Distribution> {
        if values.is_empty() {
            return None;
        }
        let mut sorted = values.to_vec();
        sorted.sort_unstable();
        let quantile = |percent: usize| {
            let rank = sorted.len() * percent;
            sorted[rank.div_ceil(100) - 1]
        };
        let median = quantile(50);
        let mut deviations: Vec<_> = sorted.iter().map(|value| value.abs_diff(median)).collect();
        deviations.sort_unstable();
        Some(Distribution {
            observations: sorted.len(),
            minimum_ns: sorted[0],
            median_ns: median,
            p95_ns: (sorted.len() >= 20).then(|| quantile(95)),
            p99_ns: (sorted.len() >= 100).then(|| quantile(99)),
            maximum_ns: *sorted.last().expect("nonempty"),
            median_absolute_deviation_ns: deviations[deviations.len().div_ceil(2) - 1],
        })
    }

    #[test]
    fn distribution_matches_reference_at_quantile_cutoffs() {
        for len in [1, 2, 19, 20, 21, 99, 100, 101, 257] {
            let values: Vec<_> = (0..len)
                .map(|index| ((index * 37 + len * 11) % 53) as u64)
                .collect();
            assert_eq!(
                distribution(&values).unwrap(),
                reference_distribution(&values).unwrap()
            );
        }
    }

    #[test]
    fn rate_preserves_wide_intermediate_and_fails_closed_on_out_of_range_result() {
        assert_eq!(super::rate(u64::MAX, 1_000_000_000).unwrap(), u64::MAX);
        assert!(super::rate(u64::MAX, 999_999_999).is_err());
        assert_eq!(super::rate(1, 3).unwrap(), 333_333_333);
        assert_eq!(super::rate(1, 1_000_000_001).unwrap(), 0);
        assert_eq!(super::rate(0, 1).unwrap(), 0);
    }

    #[test]
    fn distribution_does_not_mutate_input_and_rejects_empty_input() {
        let values = [u64::MAX, 0, 7, 7, 1];
        let original = values;
        let actual = distribution(&values).unwrap();
        assert_eq!(values, original);
        assert_eq!(Some(actual), reference_distribution(&values));
        assert_eq!(
            distribution(&[]).unwrap_err().to_string(),
            "cannot summarize empty observations"
        );
    }
}
