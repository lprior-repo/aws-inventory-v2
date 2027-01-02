#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use time::{Duration, OffsetDateTime};

use inventory_assessment::evidence::fact::CoverageClass;
use inventory_assessment::ops::o26::{
    Confidence, HeadroomDirection, MAX_QUOTA_PRESSURE_INPUTS, QuotaForecastDerivation,
    QuotaForecastWindow, QuotaPressure, QuotaPressureInput, QuotaRankingError, rank_quota_pressure,
};
use inventory_assessment::ops::quota_forecast::{
    QuotaForecastPairingError, QuotaPeriod, QuotaUsageObservation, QuotaUsageObservationInput,
};
use inventory_assessment::ops::quota_pressure_report::{
    QuotaPressureReportInput, build_quota_pressure_report,
};
use inventory_assessment::ops::quota_usage_window::QuotaUsagePoint;
use inventory_assessment::ops::quota_value::{
    QuotaCode, QuotaQuantity, QuotaSnapshotRecord, QuotaUnit, QuotaValue, parse_quota_value,
};
use inventory_core::inventory::ServiceId;

fn quota(
    account: &'static str,
    region: &'static str,
    limit: &str,
    usage: Option<&str>,
) -> Result<QuotaValue, Box<dyn std::error::Error>> {
    Ok(parse_quota_value(&QuotaSnapshotRecord {
        code: "L-1",
        account,
        region,
        limit,
        usage,
        unit: "requests/second",
    })?)
}

fn observation(
    quota: &QuotaValue,
    service: &ServiceId,
    period: QuotaPeriod,
    timestamp: OffsetDateTime,
    usage: &str,
) -> Result<QuotaUsageObservation, Box<dyn std::error::Error>> {
    Ok(QuotaUsageObservation::new(QuotaUsageObservationInput {
        account: quota.account.clone(),
        region: quota.region.clone(),
        code: QuotaCode::parse(quota.code.as_str())?,
        unit: QuotaUnit::parse(quota.unit.as_str())?,
        service: service.clone(),
        period,
        point: QuotaUsagePoint::new(timestamp, Some(QuotaQuantity::parse(usage)?)),
    }))
}

#[test]
fn public_ranking_orders_95_before_80_and_keeps_invalid_denominator_unavailable()
-> Result<(), Box<dyn std::error::Error>> {
    let lower = quota("123456789012", "us-east-1", "100", Some("80"))?;
    let higher = quota("123456789012", "us-east-1", "100", Some("95"))?;
    let inputs = [
        QuotaPressureInput {
            quota: Some(&lower),
            coverage: CoverageClass::Fresh,
            forecast: None,
        },
        QuotaPressureInput {
            quota: Some(&higher),
            coverage: CoverageClass::Fresh,
            forecast: None,
        },
    ];

    let ranked = rank_quota_pressure(&inputs)?;
    let [critical, high] = ranked.as_slice() else {
        return Err("ranking must retain both comparable quotas".into());
    };
    assert_eq!(critical.quota(), Some(&higher));
    assert_eq!(critical.pressure(), QuotaPressure::Critical);
    assert_eq!(critical.threshold_percent(), Some(95));
    assert_eq!(critical.confidence(), Confidence::Verified);
    assert_eq!(high.quota(), Some(&lower));
    assert_eq!(high.pressure(), QuotaPressure::High);
    assert_eq!(high.threshold_percent(), Some(80));
    assert_eq!(
        critical.headroom().map(|value| value.direction()),
        Some(HeadroomDirection::Available)
    );
    assert_eq!(critical.exhaustion_at_utc(), None);

    let invalid = quota("123456789012", "us-east-1", "0", Some("0"))?;
    let invalid_input = [QuotaPressureInput {
        quota: Some(&invalid),
        coverage: CoverageClass::Fresh,
        forecast: None,
    }];
    let unavailable = rank_quota_pressure(&invalid_input)?;
    assert_eq!(unavailable.len(), 1);
    assert_eq!(unavailable[0].pressure(), QuotaPressure::Unavailable);
    assert_eq!(unavailable[0].confidence(), Confidence::Unavailable);
    assert_eq!(unavailable[0].threshold_percent(), None);
    assert_eq!(unavailable[0].headroom(), None);
    assert_eq!(unavailable[0].exhaustion_at_utc(), None);
    assert_eq!(unavailable[0].quota(), Some(&invalid));

    let recovered = rank_quota_pressure(&inputs)?;
    assert_eq!(recovered, ranked);
    let prior_success_then_invalid = [
        inputs[0].clone(),
        QuotaPressureInput {
            quota: Some(&invalid),
            coverage: CoverageClass::Fresh,
            forecast: None,
        },
    ];
    let after_invalid = rank_quota_pressure(&prior_success_then_invalid)?;
    assert_eq!(after_invalid.len(), 2);
    assert_eq!(after_invalid[0].pressure(), QuotaPressure::High);
    assert_eq!(after_invalid[1].pressure(), QuotaPressure::Unavailable);
    assert_eq!(after_invalid[1].confidence(), Confidence::Unavailable);
    assert_eq!(after_invalid[1].threshold_percent(), None);
    assert_eq!(after_invalid[1].headroom(), None);
    assert_eq!(after_invalid[1].exhaustion_at_utc(), None);
    assert_eq!(rank_quota_pressure(&inputs)?, ranked);

    let report_inputs = [
        QuotaPressureReportInput::new(Some(&lower), CoverageClass::Fresh, None),
        QuotaPressureReportInput::new(Some(&higher), CoverageClass::Fresh, None),
        QuotaPressureReportInput::new(Some(&invalid), CoverageClass::Fresh, None),
    ];
    let report = build_quota_pressure_report(&report_inputs)?;
    assert_eq!(report.rows().len(), 3);
    assert_eq!(report.rows()[0].quota(), Some(&higher));
    assert_eq!(report.rows()[2].pressure(), QuotaPressure::Unavailable);
    assert_eq!(report.rows()[2].confidence(), Confidence::Unavailable);
    assert_eq!(report.rows()[2].threshold_percent(), None);
    assert_eq!(report.rows()[2].headroom(), None);
    assert_eq!(report.highest_pressure(), None);

    let valid_after_invalid = build_quota_pressure_report(&report_inputs[..2])?;
    assert_eq!(valid_after_invalid.rows().len(), 2);
    assert_eq!(valid_after_invalid.rows()[0].quota(), Some(&higher));
    assert_eq!(
        valid_after_invalid.rows()[0].pressure(),
        QuotaPressure::Critical
    );
    assert_eq!(valid_after_invalid.rows()[1].quota(), Some(&lower));
    assert_eq!(
        valid_after_invalid
            .highest_pressure()
            .and_then(|row| row.quota()),
        Some(&higher)
    );
    assert_eq!(
        valid_after_invalid
            .rows()
            .iter()
            .map(|row| row.headroom().map(|headroom| headroom.whole()))
            .collect::<Vec<_>>(),
        [Some(5), Some(20)]
    );
    let other_region = quota("210987654321", "eu-west-1", "100", Some("99"))?;
    let incomparable = [
        QuotaPressureReportInput::new(Some(&higher), CoverageClass::Fresh, None),
        QuotaPressureReportInput::new(Some(&other_region), CoverageClass::Fresh, None),
    ];
    assert_eq!(
        build_quota_pressure_report(&incomparable)?.highest_pressure(),
        None
    );

    let higher_account = quota("999999999999", "us-east-1", "100", Some("99"))?;
    let comparable_across_accounts = [
        QuotaPressureReportInput::new(Some(&higher), CoverageClass::Fresh, None),
        QuotaPressureReportInput::new(Some(&higher_account), CoverageClass::Fresh, None),
    ];
    assert_eq!(
        build_quota_pressure_report(&comparable_across_accounts)?
            .highest_pressure()
            .and_then(|row| row.quota()),
        Some(&higher_account)
    );
    Ok(())
}

#[test]
fn near_miss_and_over_limit_values_keep_exact_pressure_and_headroom()
-> Result<(), Box<dyn std::error::Error>> {
    let at_94 = quota("123456789012", "us-east-1", "100", Some("94"))?;
    let at_79 = quota("123456789012", "us-east-1", "100", Some("79"))?;
    let over = quota("123456789012", "us-east-1", "100", Some("101"))?;
    let inputs = [
        QuotaPressureInput {
            quota: Some(&at_94),
            coverage: CoverageClass::Fresh,
            forecast: None,
        },
        QuotaPressureInput {
            quota: Some(&at_79),
            coverage: CoverageClass::Fresh,
            forecast: None,
        },
        QuotaPressureInput {
            quota: Some(&over),
            coverage: CoverageClass::Fresh,
            forecast: None,
        },
    ];

    let ranked = rank_quota_pressure(&inputs)?;
    assert_eq!(ranked.len(), 3);
    assert_eq!(ranked[0].quota(), Some(&over));
    assert_eq!(ranked[0].pressure(), QuotaPressure::Critical);
    assert_eq!(
        ranked[0].headroom().map(|value| value.direction()),
        Some(HeadroomDirection::OverLimit)
    );
    assert_eq!(ranked[0].headroom().map(|value| value.whole()), Some(1));
    assert_eq!(
        ranked[0]
            .headroom()
            .map(|value| value.fractional_millionths()),
        Some(0)
    );
    assert_eq!(ranked[1].quota(), Some(&at_94));
    assert_eq!(ranked[1].pressure(), QuotaPressure::High);
    assert_eq!(ranked[1].threshold_percent(), Some(80));
    assert_eq!(
        ranked[1].headroom().map(|value| value.direction()),
        Some(HeadroomDirection::Available)
    );
    assert_eq!(ranked[1].headroom().map(|value| value.whole()), Some(6));
    assert_eq!(
        ranked[1]
            .headroom()
            .map(|value| value.fractional_millionths()),
        Some(0)
    );
    assert_eq!(ranked[2].quota(), Some(&at_79));
    assert_eq!(ranked[2].pressure(), QuotaPressure::BelowWatch);
    assert_eq!(ranked[2].threshold_percent(), None);

    let fractional = quota("123456789012", "us-east-1", "100", Some("99.5"))?;
    let fractional_ranked = rank_quota_pressure(&[QuotaPressureInput {
        quota: Some(&fractional),
        coverage: CoverageClass::Fresh,
        forecast: None,
    }])?;
    assert_eq!(
        fractional_ranked[0]
            .headroom()
            .map(|value| value.direction()),
        Some(HeadroomDirection::Available)
    );
    assert_eq!(
        fractional_ranked[0].headroom().map(|value| value.whole()),
        Some(0)
    );
    assert_eq!(
        fractional_ranked[0]
            .headroom()
            .map(|value| value.fractional_millionths()),
        Some(500_000)
    );
    Ok(())
}

#[test]
fn missing_or_partial_usage_is_visible_as_unknown_not_zero()
-> Result<(), Box<dyn std::error::Error>> {
    let absent = quota("123456789012", "us-east-1", "100", None)?;
    let partial = quota("123456789012", "us-east-1", "100", Some("95"))?;
    let inputs = [
        QuotaPressureInput {
            quota: Some(&absent),
            coverage: CoverageClass::Fresh,
            forecast: None,
        },
        QuotaPressureInput {
            quota: Some(&partial),
            coverage: CoverageClass::Partial,
            forecast: None,
        },
    ];
    let ranked = rank_quota_pressure(&inputs)?;
    assert_eq!(ranked.len(), 2);
    assert!(
        ranked
            .iter()
            .all(|row| row.pressure() == QuotaPressure::Unknown)
    );
    assert!(
        ranked
            .iter()
            .all(|row| row.confidence() == Confidence::Unknown)
    );
    assert!(ranked.iter().all(|row| row.threshold_percent().is_none()));
    assert!(ranked.iter().all(|row| row.headroom().is_none()));
    assert!(ranked.iter().all(|row| row.exhaustion_at_utc().is_none()));

    let verified = quota("123456789012", "us-east-1", "100", Some("80"))?;
    let mixed = [
        inputs[1].clone(),
        QuotaPressureInput {
            quota: Some(&verified),
            coverage: CoverageClass::Fresh,
            forecast: None,
        },
    ];
    let mixed_ranked = rank_quota_pressure(&mixed)?;
    assert_eq!(mixed_ranked[0].quota(), Some(&verified));
    assert_eq!(mixed_ranked[0].pressure(), QuotaPressure::High);
    assert_eq!(mixed_ranked[1].quota(), Some(&partial));
    assert_eq!(mixed_ranked[1].pressure(), QuotaPressure::Unknown);
    assert_eq!(mixed_ranked[1].confidence(), Confidence::Unknown);
    assert_eq!(mixed_ranked[1].threshold_percent(), None);
    assert_eq!(mixed_ranked[1].headroom(), None);
    assert_eq!(mixed_ranked[1].exhaustion_at_utc(), None);
    let reversed = [mixed[1].clone(), mixed[0].clone()];
    assert_eq!(rank_quota_pressure(&reversed)?, mixed_ranked);
    Ok(())
}

#[test]
fn comparable_scopes_sort_before_pressure_and_equal_ratios_use_account_order()
-> Result<(), Box<dyn std::error::Error>> {
    let eu = quota("210987654321", "eu-west-1", "100", Some("99"))?;
    let us_low = quota("210987654321", "us-east-1", "100", Some("80"))?;
    let us_high = quota("123456789012", "us-east-1", "100", Some("80"))?;
    let inputs = [
        QuotaPressureInput {
            quota: Some(&eu),
            coverage: CoverageClass::Fresh,
            forecast: None,
        },
        QuotaPressureInput {
            quota: Some(&us_low),
            coverage: CoverageClass::Fresh,
            forecast: None,
        },
        QuotaPressureInput {
            quota: Some(&us_high),
            coverage: CoverageClass::Fresh,
            forecast: None,
        },
    ];
    let ranked = rank_quota_pressure(&inputs)?;
    assert_eq!(ranked[0].quota(), Some(&eu));
    assert_eq!(ranked[1].quota(), Some(&us_high));
    assert_eq!(ranked[2].quota(), Some(&us_low));
    let reversed = [inputs[2].clone(), inputs[1].clone(), inputs[0].clone()];
    assert_eq!(rank_quota_pressure(&reversed)?, ranked);

    let other_account = quota("999999999999", "us-east-1", "100", Some("80"))?;
    let account_order = [
        QuotaPressureInput {
            quota: Some(&other_account),
            coverage: CoverageClass::Fresh,
            forecast: None,
        },
        QuotaPressureInput {
            quota: Some(&us_high),
            coverage: CoverageClass::Fresh,
            forecast: None,
        },
    ];
    let account_ranked = rank_quota_pressure(&account_order)?;
    assert_eq!(account_ranked[0].quota(), Some(&us_high));
    assert_eq!(account_ranked[1].quota(), Some(&other_account));
    Ok(())
}

#[test]
fn forecasts_require_matching_scope_and_positive_growth() -> Result<(), Box<dyn std::error::Error>>
{
    let quota_here = quota("123456789012", "us-east-1", "100", Some("95"))?;
    let quota_elsewhere = quota("123456789012", "eu-west-1", "100", Some("95"))?;
    let service = ServiceId::parse("ec2")?;
    let period = QuotaPeriod::parse("2026-12")?;
    let start = OffsetDateTime::UNIX_EPOCH;
    let end = start + Duration::seconds(60);
    let observations = [
        observation(&quota_here, &service, period, start, "90")?,
        observation(&quota_here, &service, period, end, "95")?,
    ];
    let input = [QuotaPressureInput {
        quota: Some(&quota_here),
        coverage: CoverageClass::Fresh,
        forecast: Some(QuotaForecastDerivation {
            observations: &observations,
            service: service.clone(),
            period,
            window: QuotaForecastWindow { start, end },
        }),
    }];
    let accepted = rank_quota_pressure(&input)?;
    assert_eq!(
        accepted[0].exhaustion_at_utc(),
        Some(start + Duration::seconds(120))
    );

    let mismatch = [QuotaPressureInput {
        quota: Some(&quota_elsewhere),
        coverage: CoverageClass::Fresh,
        forecast: Some(QuotaForecastDerivation {
            observations: &observations,
            service: service.clone(),
            period,
            window: QuotaForecastWindow { start, end },
        }),
    }];
    assert_eq!(
        rank_quota_pressure(&mismatch),
        Err(QuotaRankingError::ForecastPairing(
            QuotaForecastPairingError::RegionMismatch
        )),
    );
    assert_eq!(rank_quota_pressure(&input)?, accepted);

    let wrong_service = ServiceId::parse("s3")?;
    let wrong_service_input = [QuotaPressureInput {
        quota: Some(&quota_here),
        coverage: CoverageClass::Fresh,
        forecast: Some(QuotaForecastDerivation {
            observations: &observations,
            service: wrong_service,
            period,
            window: QuotaForecastWindow { start, end },
        }),
    }];
    assert_eq!(
        rank_quota_pressure(&wrong_service_input),
        Err(QuotaRankingError::ForecastPairing(
            QuotaForecastPairingError::ServiceMismatch
        )),
    );

    let wrong_period = QuotaPeriod::parse("2027-01")?;
    let wrong_period_input = [QuotaPressureInput {
        quota: Some(&quota_here),
        coverage: CoverageClass::Fresh,
        forecast: Some(QuotaForecastDerivation {
            observations: &observations,
            service: service.clone(),
            period: wrong_period,
            window: QuotaForecastWindow { start, end },
        }),
    }];
    assert_eq!(
        rank_quota_pressure(&wrong_period_input),
        Err(QuotaRankingError::ForecastPairing(
            QuotaForecastPairingError::PeriodMismatch
        )),
    );
    let wrong_unit = QuotaValue {
        unit: QuotaUnit::parse("bytes/second")?,
        ..quota_here.clone()
    };
    let wrong_unit_input = [QuotaPressureInput {
        quota: Some(&wrong_unit),
        coverage: CoverageClass::Fresh,
        forecast: Some(QuotaForecastDerivation {
            observations: &observations,
            service: service.clone(),
            period,
            window: QuotaForecastWindow { start, end },
        }),
    }];
    assert_eq!(
        rank_quota_pressure(&wrong_unit_input),
        Err(QuotaRankingError::ForecastPairing(
            QuotaForecastPairingError::UnitMismatch
        )),
    );

    let non_fresh = [QuotaPressureInput {
        quota: Some(&quota_here),
        coverage: CoverageClass::Partial,
        forecast: Some(QuotaForecastDerivation {
            observations: &observations,
            service: service.clone(),
            period,
            window: QuotaForecastWindow { start, end },
        }),
    }];
    let non_fresh_ranked = rank_quota_pressure(&non_fresh)?;
    assert_eq!(non_fresh_ranked[0].pressure(), QuotaPressure::Unknown);
    assert_eq!(non_fresh_ranked[0].exhaustion_at_utc(), None);

    let flat = [
        observation(&quota_here, &service, period, start, "90")?,
        observation(&quota_here, &service, period, end, "90")?,
    ];
    let no_growth = [QuotaPressureInput {
        quota: Some(&quota_here),
        coverage: CoverageClass::Fresh,
        forecast: Some(QuotaForecastDerivation {
            observations: &flat,
            service: service.clone(),
            period,
            window: QuotaForecastWindow { start, end },
        }),
    }];
    assert_eq!(
        rank_quota_pressure(&no_growth)?[0].exhaustion_at_utc(),
        None
    );

    let at_limit =
        vec![QuotaPressureInput::new(None, CoverageClass::Fresh, None); MAX_QUOTA_PRESSURE_INPUTS];
    assert_eq!(
        rank_quota_pressure(&at_limit)?.len(),
        MAX_QUOTA_PRESSURE_INPUTS
    );
    let oversized = vec![input[0].clone(); MAX_QUOTA_PRESSURE_INPUTS + 1];
    assert_eq!(
        rank_quota_pressure(&oversized),
        Err(QuotaRankingError::InputLimitExceeded)
    );
    let oversized_observations = vec![observations[0].clone(); MAX_QUOTA_PRESSURE_INPUTS + 1];
    let too_many_observations = [QuotaPressureInput {
        quota: Some(&quota_here),
        coverage: CoverageClass::Fresh,
        forecast: Some(QuotaForecastDerivation {
            observations: &oversized_observations,
            service: service.clone(),
            period,
            window: QuotaForecastWindow { start, end },
        }),
    }];
    assert_eq!(
        rank_quota_pressure(&too_many_observations),
        Err(QuotaRankingError::InputLimitExceeded)
    );
    Ok(())
}
