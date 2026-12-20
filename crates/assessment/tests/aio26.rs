use time::{Duration, OffsetDateTime};

use inventory_assessment::evidence::fact::CoverageClass;
use inventory_assessment::ops::o26::{
    Confidence, HeadroomDirection, QuotaForecastDerivation, QuotaForecastWindow, QuotaPressure,
    QuotaPressureInput, QuotaRankingError, rank_quota_pressure,
};
use inventory_assessment::ops::quota_forecast::{
    QuotaForecastPairingError, QuotaPeriod, QuotaUsageObservation,
};
use inventory_assessment::ops::quota_usage_window::QuotaUsagePoint;
use inventory_assessment::ops::quota_value::{
    QuotaQuantity, QuotaSnapshotRecord, QuotaValue, parse_quota_value,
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
    Ok(QuotaUsageObservation::new(
        quota.account.clone(),
        quota.region.clone(),
        quota.code.clone(),
        quota.unit.clone(),
        service.clone(),
        period,
        QuotaUsagePoint::new(timestamp, Some(QuotaQuantity::parse(usage)?)),
    ))
}

#[test]
fn ranking_replays_threshold_order_and_rejects_invalid_denominator_without_stale_success()
-> Result<(), Box<dyn std::error::Error>> {
    let low = quota("123456789012", "us-east-1", "100", Some("80"))?;
    let critical = quota("123456789012", "us-east-1", "100", Some("95"))?;
    let inputs = [
        QuotaPressureInput {
            quota: Some(&low),
            coverage: CoverageClass::Fresh,
            forecast: None,
        },
        QuotaPressureInput {
            quota: Some(&critical),
            coverage: CoverageClass::Fresh,
            forecast: None,
        },
    ];

    let accepted = rank_quota_pressure(&inputs)?;
    let replay = rank_quota_pressure(&inputs)?;
    assert_eq!(replay, accepted);
    assert_eq!(accepted.len(), 2);
    assert_eq!(accepted[0].pressure(), QuotaPressure::Critical);
    assert_eq!(accepted[1].pressure(), QuotaPressure::High);
    assert_eq!(accepted[0].confidence(), Confidence::Verified);
    assert_eq!(accepted[0].exhaustion_at_utc(), None);
    assert_eq!(accepted[1].exhaustion_at_utc(), None);
    assert_eq!(accepted[0].threshold_percent(), Some(95));
    assert_eq!(accepted[1].threshold_percent(), Some(80));
    let headroom = accepted[0]
        .headroom()
        .ok_or("known usage must provide headroom")?;
    assert_eq!(headroom.direction(), HeadroomDirection::Available);
    assert_eq!((headroom.whole(), headroom.fractional()), (5, 0));

    let zero_limit = quota("123456789012", "us-east-1", "0", Some("0"))?;
    let invalid = [QuotaPressureInput {
        quota: Some(&zero_limit),
        coverage: CoverageClass::Fresh,
        forecast: None,
    }];
    assert_eq!(
        rank_quota_pressure(&invalid),
        Err(QuotaRankingError::InvalidDenominator)
    );
    assert_eq!(rank_quota_pressure(&inputs)?, accepted);

    let unknown = quota("123456789012", "us-east-1", "100", None)?;
    let rejected_then_recovered = [
        QuotaPressureInput {
            quota: Some(&unknown),
            coverage: CoverageClass::Fresh,
            forecast: None,
        },
        QuotaPressureInput {
            quota: Some(&critical),
            coverage: CoverageClass::Fresh,
            forecast: None,
        },
    ];
    let result = rank_quota_pressure(&rejected_then_recovered)?;
    assert_eq!(result.len(), 2);
    assert_eq!(result[0].pressure(), QuotaPressure::Critical);
    assert_eq!(result[1].pressure(), QuotaPressure::Unknown);
    assert_eq!(result[1].confidence(), Confidence::Unknown);
    assert_eq!(result[1].headroom(), None);
    Ok(())
}

#[test]
fn forecast_requires_identity_paired_increasing_observations()
-> Result<(), Box<dyn std::error::Error>> {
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

    let ranked = [QuotaPressureInput {
        quota: Some(&quota_here),
        coverage: CoverageClass::Fresh,
        forecast: Some(QuotaForecastDerivation {
            observations: &observations,
            service: service.clone(),
            period,
            window: QuotaForecastWindow { start, end },
        }),
    }];
    let accepted = rank_quota_pressure(&ranked)?;
    assert_eq!(accepted[0].pressure(), QuotaPressure::Critical);
    assert_eq!(accepted[0].confidence(), Confidence::Verified);
    assert_eq!(
        accepted[0].exhaustion_at_utc(),
        Some(start + Duration::seconds(120))
    );

    let cross_quota = [QuotaPressureInput {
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
        rank_quota_pressure(&cross_quota),
        Err(QuotaRankingError::ForecastPairing(
            QuotaForecastPairingError::RegionMismatch
        ))
    );
    assert_eq!(rank_quota_pressure(&ranked)?, accepted);

    let flat_observations = [
        observation(&quota_here, &service, period, start, "90")?,
        observation(&quota_here, &service, period, end, "90")?,
    ];
    let no_growth = [QuotaPressureInput {
        quota: Some(&quota_here),
        coverage: CoverageClass::Fresh,
        forecast: Some(QuotaForecastDerivation {
            observations: &flat_observations,
            service,
            period,
            window: QuotaForecastWindow { start, end },
        }),
    }];
    let unknown = rank_quota_pressure(&no_growth)?;
    assert_eq!(unknown[0].confidence(), Confidence::Verified);
    assert_eq!(unknown[0].exhaustion_at_utc(), None);
    Ok(())
}
