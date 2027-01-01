use super::{ApiLatencyMetrics, Histogram, LatencySummary, duration_ns};
use crate::check_eq;
use std::time::Duration;

#[test]
fn given_log2_boundary_durations_when_recorded_then_each_sample_lands_in_its_exclusive_bucket()
-> Result<(), Box<dyn std::error::Error>> {
    let histogram = Histogram::default();
    histogram.record(Duration::from_nanos(0));
    histogram.record(Duration::from_nanos(1));
    (1_u32..=10).for_each(|exponent| {
        histogram.record(Duration::from_nanos(1_u64 << exponent));
        histogram.record(Duration::from_nanos((1_u64 << (exponent + 1)) - 1));
    });
    let counts = histogram.bucket_counts();
    check_eq(counts.iter().sum::<u64>(), 22)?;
    for (bucket, count) in counts.iter().enumerate() {
        let expected = match bucket {
            0..=10 => 2,
            _ => 0,
        };
        check_eq(*count, expected)?;
    }
    let summary = histogram.summary();
    check_eq(summary.samples, 22)?;
    check_eq(summary.max_ns, (1_u64 << 11) - 1)?;
    let zeros = Histogram::default();
    zeros.record(Duration::ZERO);
    zeros.record(Duration::ZERO);
    zeros.record(Duration::ZERO);
    check_eq(zeros.bucket_counts().into_iter().next(), Some(3))?;
    check_eq(zeros.bucket_counts().iter().sum::<u64>(), 3)?;
    check_eq(zeros.summary().samples, 3)?;
    check_eq(zeros.summary().max_ns, 0)?;
    Ok(())
}

#[test]
fn given_durations_exceeding_u64_nanos_when_measured_then_they_clamp_to_u64_max()
-> Result<(), Box<dyn std::error::Error>> {
    check_eq(duration_ns(Duration::new(u64::MAX, 0)), u64::MAX)?;
    check_eq(duration_ns(Duration::from_nanos(u64::MAX)), u64::MAX)?;
    check_eq(duration_ns(Duration::from_nanos(123)), 123)?;
    let histogram = Histogram::default();
    histogram.record(Duration::new(u64::MAX, 0));
    histogram.record(Duration::from_nanos(u64::MAX));
    let counts = histogram.bucket_counts();
    check_eq(counts.iter().sum::<u64>(), 2)?;
    check_eq(counts.iter().last().copied(), Some(2))?;
    check_eq(
        histogram.summary(),
        LatencySummary {
            samples: 2,
            p50_ns: u64::MAX,
            p99_ns: u64::MAX,
            p999_ns: u64::MAX,
            max_ns: u64::MAX,
        },
    )?;
    Ok(())
}

#[test]
fn given_sparse_bucket_distribution_when_summarized_then_percentiles_use_bucket_ceiling()
-> Result<(), Box<dyn std::error::Error>> {
    let histogram = Histogram::default();
    (0..3).for_each(|_| histogram.record(Duration::from_nanos(1)));
    (0..2).for_each(|_| histogram.record(Duration::from_nanos(4)));
    histogram.record(Duration::from_nanos(8));
    let counts = histogram.bucket_counts();
    let occupied = counts
        .iter()
        .enumerate()
        .filter(|(_, count)| **count != 0)
        .map(|(bucket, count)| (bucket, *count))
        .collect::<Vec<_>>();
    check_eq(occupied, vec![(0_usize, 3_u64), (2, 2), (3, 1)])?;
    let summary = histogram.summary();
    check_eq(summary.samples, 6)?;
    check_eq(summary.max_ns, 8)?;
    check_eq(summary.p50_ns, 1)?;
    check_eq(summary.p99_ns, 15)?;
    check_eq(summary.p999_ns, 15)?;
    Ok(())
}

#[test]
fn given_unregistered_service_when_recorded_then_overall_counts_and_service_stays_hidden()
-> Result<(), Box<dyn std::error::Error>> {
    let metrics = ApiLatencyMetrics::default();
    metrics.record("ghost", Duration::from_nanos(9));
    let hidden_summary = metrics.summary();
    check_eq(hidden_summary.overall.samples, 1)?;
    check_eq(hidden_summary.overall.max_ns, 9)?;
    check_eq(hidden_summary.top_services_by_max.len(), 0)?;
    metrics.register_services(["ghost"]);
    let after_register_summary = metrics.summary();
    check_eq(after_register_summary.top_services_by_max.len(), 0)?;
    metrics.record("ghost", Duration::from_nanos(5));
    let final_summary = metrics.summary();
    check_eq(final_summary.overall.samples, 2)?;
    check_eq(final_summary.overall.max_ns, 9)?;
    check_eq(final_summary.top_services_by_max.len(), 1)?;
    let ghost = final_summary
        .top_services_by_max
        .iter()
        .find(|service| service.service.as_ref() == "ghost");
    check_eq(
        ghost.map(|service| (service.samples, service.max_ns)),
        Some((1, 5)),
    )?;
    Ok(())
}

#[test]
fn given_re_registration_after_recording_when_summarized_then_existing_service_state_is_preserved()
-> Result<(), Box<dyn std::error::Error>> {
    let metrics = ApiLatencyMetrics::default();
    metrics.register_services(["alpha"]);
    metrics.record("alpha", Duration::from_nanos(7));
    metrics.register_services(["alpha", "beta"]);
    let after_reregister_summary = metrics.summary();
    let original = after_reregister_summary
        .top_services_by_max
        .iter()
        .find(|service| service.service.as_ref() == "alpha");
    check_eq(
        original.map(|service| (service.samples, service.max_ns)),
        Some((1, 7)),
    )?;
    metrics.record("alpha", Duration::from_nanos(3));
    metrics.record("beta", Duration::from_nanos(100));
    let final_summary = metrics.summary();
    check_eq(final_summary.overall.samples, 3)?;
    let alpha = final_summary
        .top_services_by_max
        .iter()
        .find(|service| service.service.as_ref() == "alpha");
    check_eq(
        alpha.map(|service| (service.samples, service.max_ns)),
        Some((2, 7)),
    )?;
    check_eq(
        final_summary
            .top_services_by_max
            .first()
            .map(|service| service.service.as_ref()),
        Some("beta"),
    )?;
    Ok(())
}

#[test]
fn given_more_tied_services_than_top_slots_when_summarized_then_smallest_names_fill_the_table()
-> Result<(), Box<dyn std::error::Error>> {
    let metrics = ApiLatencyMetrics::default();
    let names = (0_u64..22)
        .map(|index| format!("svc-{index:02}"))
        .collect::<Vec<_>>();
    metrics.register_services(names.iter().map(String::as_str));
    names
        .iter()
        .for_each(|name| metrics.record(name, Duration::from_nanos(50)));
    let summary = metrics.summary();
    check_eq(summary.overall.samples, 22)?;
    check_eq(summary.top_services_by_max.len(), 20)?;
    let kept = summary
        .top_services_by_max
        .iter()
        .map(|service| (service.service.clone(), service.samples, service.max_ns))
        .collect::<Vec<_>>();
    let expected = (0_u64..20)
        .map(|index| (format!("svc-{index:02}").into_boxed_str(), 1, 50))
        .collect::<Vec<_>>();
    check_eq(kept, expected)?;
    Ok(())
}
