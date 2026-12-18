pub(super) type Sample = (u64, u64, u64);
pub(super) type Window = (std::time::Instant, u64, u64, u64);
fn validate(samples: &[Sample]) -> Result<(), String> {
    if samples
        .first()
        .is_some_and(|sample| sample.0 != 0 || sample.2 > sample.1)
    {
        return Err("invalid proxy recording origin".into());
    }
    samples.windows(2).try_for_each(|pair| {
        let mut pair = pair.iter();
        let a = pair.next().ok_or("missing sample")?;
        let b = pair.next().ok_or("missing sample")?;
        if b.0 <= a.0
            || b.1 < a.1
            || b.2 < a.2
            || b.2 > b.1
            || b.2.saturating_sub(a.2) > b.1.saturating_sub(a.1)
        {
            return Err("nonmonotonic proxy recording".into());
        }
        Ok(())
    })
}
fn scale(value: u64, multiplier: u64, divisor: u64) -> Result<u64, String> {
    let value = u128::from(value)
        .checked_mul(u128::from(multiplier))
        .and_then(|value| value.checked_div(u128::from(divisor)))
        .ok_or("undefined proxy ratio")?;
    u64::try_from(value).map_err(|error| error.to_string())
}
fn at(samples: &[Sample], elapsed: u64) -> Result<Sample, String> {
    let index = samples.partition_point(|sample| sample.0 <= elapsed);
    let left = index
        .checked_sub(1)
        .and_then(|index| samples.get(index))
        .ok_or("missing proxy origin")?;
    if left.0 == elapsed {
        return Ok(*left);
    }
    let right = samples.get(index).ok_or("missing proxy endpoint")?;
    let span = right.0.saturating_sub(left.0);
    let offset = elapsed.saturating_sub(left.0);
    Ok((
        elapsed,
        left.1
            .saturating_add(scale(right.1.saturating_sub(left.1), offset, span)?),
        left.2
            .saturating_add(scale(right.2.saturating_sub(left.2), offset, span)?),
    ))
}
pub(super) fn measurements(
    samples: &[Sample],
    rps: u32,
) -> Result<Vec<(&'static str, Option<u64>)>, String> {
    validate(samples)?;
    if rps == 0 {
        return Err("proxy quota is zero".into());
    }
    let end = samples.last().ok_or("empty proxy recording")?;
    let steady = if end.0 >= 2 {
        let start = at(samples, end.0 / 2)?;
        Some(scale(
            admitted(*end, start),
            1_000,
            end.0.saturating_sub(start.0),
        )?)
    } else {
        None
    };
    let share = if end.0 > 30_000 {
        let start = at(samples, 30_000)?;
        let decisions = end.1.saturating_sub(start.1);
        if decisions == 0 {
            None
        } else {
            Some(scale(end.2.saturating_sub(start.2), 1_000_000, decisions)?)
        }
    } else {
        None
    };
    let ramp = samples
        .iter()
        .filter(|sample| sample.0 >= 1000)
        .try_fold(None, |found, end| {
            if found.is_some() {
                return Ok::<_, String>(found);
            }
            let start = at(samples, end.0.saturating_sub(1000))?;
            Ok((u128::from(admitted(*end, start)).saturating_mul(10)
                >= u128::from(rps).saturating_mul(9))
            .then_some(end.0))
        })?;
    Ok(vec![
        ("proxy.peak_admissions_10s", peak_admissions(samples)),
        ("proxy.steady_requests_per_second", steady),
        ("proxy.throttle_ppm_after_30s", share),
        ("proxy.ms_to_90_percent_of_limit", ramp),
    ])
}
// Count only complete sample intervals inside a trailing ten-second window.
// Never interpolate a burst across the boundary to manufacture a pass.
fn peak_admissions(samples: &[Sample]) -> Option<u64> {
    if samples.last()?.0 < 10_000 {
        return None;
    }
    samples
        .iter()
        .filter_map(|&end| {
            // Include the measured initial prefix when a delayed tick crosses
            // the boundary. It gives a lower bound for the complete window.
            let lower = end.0.saturating_sub(10_000);
            let index = samples.partition_point(|sample| sample.0 < lower);
            samples.get(index).map(|&start| admitted(end, start))
        })
        .max()
}
fn admitted(end: Sample, start: Sample) -> u64 {
    end.1
        .saturating_sub(start.1)
        .saturating_sub(end.2.saturating_sub(start.2))
}

pub(super) fn aggregate(
    windows: &[Window],
    origin: std::time::Instant,
    end: std::time::Instant,
) -> Result<Vec<Sample>, String> {
    let mut result = Vec::new();
    let mut intervals = windows
        .iter()
        .filter_map(|(started, _, _, _)| {
            let elapsed = end.saturating_duration_since(*started).as_millis();
            u64::try_from(elapsed).ok().map(|elapsed| elapsed.min(36_000))
        })
        .collect::<Vec<_>>();
    intervals.push(0);
    intervals.sort_unstable();
    intervals.dedup();
    intervals
        .into_iter()
        .try_for_each(|elapsed| -> Result<(), String> {
            let at = origin
                .checked_add(std::time::Duration::from_millis(elapsed))
                .ok_or("proxy aggregation time overflow")?;
            let (requests, throttles) = windows.iter().try_fold(
                (0_u64, 0_u64),
                |(requests, throttles), (started, start_requests, start_throttles, samples)| {
                    let local = at
                        .saturating_duration_since(*started)
                        .as_millis();
                    let local = u64::try_from(local).map_err(text)?.min(36_000);
                    let sample = at_sample(samples, local)?;
                    Ok::<_, String>((
                        requests.checked_add(sample.1).ok_or("proxy request total overflow")?,
                        throttles.checked_add(sample.2).ok_or("proxy throttle total overflow")?,
                    ))
                },
            )?;
            if requests >= 0 {
                append(&mut result, (elapsed, requests, throttles))?;
            }
            Ok(())
        })?;
    let _ = (origin, end);
    Ok(result)
}

fn at_sample(samples: &[Sample], elapsed: u64) -> Result<Sample, String> {
    let index = samples.partition_point(|sample| sample.0 <= elapsed);
    samples
        .get(index.checked_sub(1).ok_or("missing proxy origin")?)
        .copied()
        .ok_or_else(|| "missing proxy sample".into())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn peak_counts_only_observed_admissions_in_a_complete_window() {
        assert_eq!(peak_admissions(&[(0, 0, 0), (9_999, 30_000, 0)]), None);
        assert_eq!(
            peak_admissions(&[(0, 5, 1), (10_000, 24_520, 6)]),
            Some(24_510)
        );
        assert_eq!(
            peak_admissions(&[(0, 0, 0), (100, 30_000, 0), (10_001, 30_001, 0)]),
            Some(30_000)
        );
        assert!(measurements(&[(0, 0, 1)], 10).is_err());
        assert!(measurements(&[(0, 100, 0), (1, 101, 2)], 10).is_err());
        assert_eq!(
            peak_admissions(&[(0, 0, 0), (1_000, 2, 0), (2_000, 3, 0), (11_001, 30_000, 0)]),
            Some(29_997)
        );
    }
    #[test]
    fn recorded_log_excludes_early_traffic_and_uses_trailing_windows() -> Result<(), String> {
        let rows = measurements(&[(0, 0, 0), (30_000, 100, 90), (40_000, 103, 91)], 20)?;
        assert_eq!(
            rows.get(2),
            Some(&("proxy.throttle_ppm_after_30s", Some(333_333)))
        );
        let rows = measurements(&[(0, 0, 0), (100, 1, 0), (1000, 17, 0), (1100, 19, 0)], 20)?;
        assert_eq!(
            rows.last(),
            Some(&("proxy.ms_to_90_percent_of_limit", Some(1100)))
        );
        let rows = measurements(&[(0, 100, 4), (1000, 140, 4), (2000, 150, 4)], 20)?;
        assert_eq!(
            rows.get(1),
            Some(&("proxy.steady_requests_per_second", Some(10)))
        );
        assert_eq!(rows.get(2), Some(&("proxy.throttle_ppm_after_30s", None)));
        assert!(measurements(&[(0, 0, 0), (100, 5, 0), (50, 6, 0)], 20).is_err());
        Ok(())
    }
    #[test]
    fn throttled_replies_are_not_admitted_throughput_or_ramp() -> Result<(), String> {
        let rows = measurements(&[(0, 0, 0), (1000, 100, 100), (2000, 200, 200)], 20)?;
        assert_eq!(
            rows.get(1),
            Some(&("proxy.steady_requests_per_second", Some(0)))
        );
        assert_eq!(
            rows.last(),
            Some(&("proxy.ms_to_90_percent_of_limit", None))
        );
        Ok(())
    }
    #[test]
    fn boundaries_and_interpolation_are_explicit() -> Result<(), String> {
        assert_eq!(at(&[(0, 0, 0), (2000, 20, 4)], 500)?, (500, 5, 1));
        assert_eq!(
            measurements(&[(0, 0, 0), (30_000, 20, 1)], 20)?.get(2),
            Some(&("proxy.throttle_ppm_after_30s", None))
        );
        assert_eq!(
            measurements(&[(0, 0, 0), (31_000, 0, 0)], 20)?.get(2),
            Some(&("proxy.throttle_ppm_after_30s", None))
        );
        assert!(measurements(&[(0, 0, 0), (31_000, 1, 2)], 20).is_err());
        assert_eq!(
            measurements(&[(0, 5, 1)], 20)?,
            vec![
                ("proxy.peak_admissions_10s", None),
                ("proxy.steady_requests_per_second", None),
                ("proxy.throttle_ppm_after_30s", None),
                ("proxy.ms_to_90_percent_of_limit", None),
            ]
        );
        assert!(measurements(&[(0, 0, 0)], 0).is_err());
        assert!(measurements(&[], 20).is_err());
        Ok(())
    }
}
