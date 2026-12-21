use super::*;

fn policy() -> CloudWatchPolicy {
    CloudWatchPolicy::default_policy()
}

fn rates(rate: i128) -> StreamRates {
    StreamRates::resolved_for_test(rate)
}

fn dashboard(days_ago: Option<i128>) -> CloudWatchResourceEvidence {
    CloudWatchResourceEvidence {
        resource_kind: ResourceKind::Dashboard,
        last_update_days_ago: days_ago,
        last_delivery_days_ago: Some(0),
        monthly_metric_records: Some(0),
        cleanup_protected_or_retained: Some(false),
    }
}

fn stream(days_ago: Option<i128>, records: i128) -> CloudWatchResourceEvidence {
    CloudWatchResourceEvidence {
        resource_kind: ResourceKind::MetricStream,
        last_update_days_ago: Some(0),
        last_delivery_days_ago: days_ago,
        monthly_metric_records: Some(records),
        cleanup_protected_or_retained: Some(false),
    }
}

#[test]
fn dormant_dashboard_flags_with_explicit_unpriced_reason() {
    assert_eq!(
        classify(
            CheckId::DormantDashboard,
            dashboard(Some(91)),
            policy(),
            rates(3),
        ),
        Classification::UnpricedHygiene
    );
}

#[cfg(not(inventory_verus))]
#[test]
fn caller_supplied_scalar_rate_is_unbound() -> Result<(), Box<dyn std::error::Error>> {
    use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

    let resource = ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::CloudWatch::MetricStream")?,
        id: ResourceId::parse("stream-prod")?,
    };
    let arbitrary = StreamRates::resolved_for_test(3_000_000);
    assert!(arbitrary.trusted_resolution);
    assert!(!arbitrary.is_bound_to(&resource, 1_735_689_600_000));
    Ok(())
}

#[cfg(not(inventory_verus))]
#[test]
fn multiple_eligible_dimensions_are_rejected_as_ambiguous() -> Result<(), Box<dyn std::error::Error>>
{
    use crate::prices::p01::Currency;
    use crate::prices::p02::{PriceInstant, ingest_offer_file};
    use crate::prices::quote::{
        ItemRateError, ItemRateQuery, RateCandidate, UnpricedReason, resolve_item_rate,
    };
    use inventory_core::inventory::Region;
    use inventory_fleet_core::Partition;

    // The quote API accepts multiple product-dimension candidates; it must
    // reject two equally eligible choices rather than pick one by order.
    let offer = br#"{"formatVersion":"v1.0","publicationDate":"2025-01-01T00:00:00Z","products":{"SKU-A":{"sku":"SKU-A","productFamily":"Metrics","attributes":{"regionCode":"us-east-1","servicecode":"AmazonCloudWatch"}}},"terms":{"OnDemand":{"SKU-A":{"SKU-A.T1":{"sku":"SKU-A","offerTermCode":"T1","effectiveDate":"2024-01-01T00:00:00Z","termAttributes":{},"priceDimensions":{"SKU-A.T1.UpdateA":{"rateCode":"SKU-A.T1.UpdateA","description":"metric update A","unit":"MetricUpdate","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.003"}},"SKU-A.T1.UpdateB":{"rateCode":"SKU-A.T1.UpdateB","description":"metric update B","unit":"MetricUpdate","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.003"}}}}}}}}"#;
    let region = Region::parse("us-east-1")?;
    let index = ingest_offer_file(Partition::Aws, region.clone(), offer)?;
    let dimensions = [
        ("regionCode", "us-east-1"),
        ("servicecode", "AmazonCloudWatch"),
    ];
    let candidates = [
        RateCandidate {
            sku: "SKU-A",
            dimension_code: "SKU-A.T1.UpdateA",
        },
        RateCandidate {
            sku: "SKU-A",
            dimension_code: "SKU-A.T1.UpdateB",
        },
    ];
    let query = ItemRateQuery {
        partition: Partition::Aws,
        region: &region,
        service_code: "AmazonCloudWatch",
        dimensions: &dimensions,
        candidates: &candidates,
        term_attributes: &[],
        applicable_to: &[],
        term_type: "OnDemand",
        currency: Currency::parse("USD")?,
        at: PriceInstant::parse("2025-01-01T00:00:00Z")?,
        tier: 0,
    };
    assert_eq!(
        resolve_item_rate(&index, query).map(|_| ()),
        Err(ItemRateError::Unpriced(UnpricedReason::AmbiguousDimension)),
    );
    Ok(())
}

#[cfg(not(inventory_verus))]
#[test]
fn stream_rate_resolver_binds_offer_instant_and_product_properties()
-> Result<(), Box<dyn std::error::Error>> {
    use crate::prices::p02::ingest_offer_file;
    use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
    use inventory_fleet_core::Partition;

    let resource = ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::CloudWatch::MetricStream")?,
        id: ResourceId::parse("stream-prod")?,
    };
    // Synthetic parser fixture only; not an AWS catalog record. It tests that
    // the indexed product and its offer dimensions, not a symbol allowlist,
    // authorize the rate.
    let offer = r#"{"formatVersion":"v1.0","publicationDate":"2025-01-01T00:00:00Z","products":{"CW-STREAM-SKU":{"sku":"CW-STREAM-SKU","productFamily":"Metrics","attributes":{"regionCode":"us-east-1","servicecode":"AmazonCloudWatch"}}},"terms":{"OnDemand":{"CW-STREAM-SKU":{"CW-STREAM-SKU.T1":{"sku":"CW-STREAM-SKU","offerTermCode":"T1","effectiveDate":"2024-01-01T00:00:00Z","termAttributes":{},"priceDimensions":{"CW-STREAM-SKU.T1.Update":{"rateCode":"CW-STREAM-SKU.T1.Update","description":"metric update","unit":"MetricUpdate","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.003"}}}}}}}}"#;
    let index = ingest_offer_file(Partition::Aws, resource.region.clone(), offer.as_bytes())?;
    let dimensions = [
        ("regionCode", "us-east-1"),
        ("servicecode", "AmazonCloudWatch"),
    ];
    // A different, otherwise identical symbol is admissible when the indexed
    // product itself carries the exact service and regional dimensions.
    let arbitrary_bound_offer = offer.replace("CW-STREAM-SKU", "CALLER-SUPPLIED-PRICE");
    let arbitrary_bound_index = ingest_offer_file(
        Partition::Aws,
        resource.region.clone(),
        arbitrary_bound_offer.as_bytes(),
    )?;
    let arbitrary_bound_rate = StreamRates::resolve(
        &arbitrary_bound_index,
        &resource,
        "CALLER-SUPPLIED-PRICE",
        "CALLER-SUPPLIED-PRICE.T1.Update",
        &dimensions,
        1_735_689_600_000,
    );
    assert_ne!(arbitrary_bound_rate, StreamRates::unresolved());
    assert!(arbitrary_bound_rate.is_bound_to(&resource, 1_735_689_600_000));

    let untrusted_dimensions_offer = offer
        .replace("CW-STREAM-SKU", "CALLER-SUPPLIED-PRICE")
        .replace("AmazonCloudWatch", "UntrustedService");
    let untrusted_dimensions_index = ingest_offer_file(
        Partition::Aws,
        resource.region.clone(),
        untrusted_dimensions_offer.as_bytes(),
    )?;
    let untrusted_dimensions = [
        ("regionCode", "us-east-1"),
        ("servicecode", "UntrustedService"),
    ];
    assert_eq!(
        StreamRates::resolve(
            &untrusted_dimensions_index,
            &resource,
            "CALLER-SUPPLIED-PRICE",
            "CALLER-SUPPLIED-PRICE.T1.Update",
            &untrusted_dimensions,
            1_735_689_600_000,
        ),
        StreamRates::unresolved(),
    );
    assert_eq!(
        StreamRates::resolve(
            &index,
            &resource,
            "ARBITRARY-UNBOUND-SYMBOL",
            "CW-STREAM-SKU.T1.Update",
            &dimensions,
            1_735_689_600_000,
        ),
        StreamRates::unresolved(),
    );
    let wrong_family_offer = arbitrary_bound_offer.replace("Metrics", "UntrustedFamily");
    let wrong_family_index = ingest_offer_file(
        Partition::Aws,
        resource.region.clone(),
        wrong_family_offer.as_bytes(),
    )?;
    assert_eq!(
        StreamRates::resolve(
            &wrong_family_index,
            &resource,
            "CALLER-SUPPLIED-PRICE",
            "CALLER-SUPPLIED-PRICE.T1.Update",
            &dimensions,
            1_735_689_600_000,
        ),
        StreamRates::unresolved(),
    );
    let wrong_kind_resource = ResourceKey {
        kind: Kind::parse("AWS::CloudWatch::Dashboard")?,
        ..resource.clone()
    };
    assert_eq!(
        StreamRates::resolve(
            &index,
            &wrong_kind_resource,
            "CW-STREAM-SKU",
            "CW-STREAM-SKU.T1.Update",
            &dimensions,
            1_735_689_600_000,
        ),
        StreamRates::unresolved(),
    );
    let stale_index = ingest_offer_file(
        Partition::Aws,
        resource.region.clone(),
        br#"{"formatVersion":"v1.0","publicationDate":"2025-01-01T00:00:00Z","products":{"CW-STREAM-SKU":{"sku":"CW-STREAM-SKU","productFamily":"Metrics","attributes":{"regionCode":"us-east-1","servicecode":"AmazonCloudWatch"}}},"terms":{"OnDemand":{"CW-STREAM-SKU":{"CW-STREAM-SKU.T1":{"sku":"CW-STREAM-SKU","offerTermCode":"T1","effectiveDate":"2024-01-01T00:00:00Z","termAttributes":{},"priceDimensions":{"CW-STREAM-SKU.T1.Update":{"rateCode":"CW-STREAM-SKU.T1.Update","description":"metric update","unit":"MetricUpdate","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"EUR":"0.003"}}}}}}}}"#,
    )?;
    assert_eq!(
        StreamRates::resolve(
            &stale_index,
            &resource,
            "CW-STREAM-SKU",
            "CW-STREAM-SKU.T1.Update",
            &dimensions,
            1_735_689_600_000,
        ),
        StreamRates::unresolved(),
    );
    let resolved = StreamRates::resolve(
        &index,
        &resource,
        "CW-STREAM-SKU",
        "CW-STREAM-SKU.T1.Update",
        &dimensions,
        1_735_689_600_000,
    );
    assert!(resolved.is_bound_to(&resource, 1_735_689_600_000));
    assert!(!resolved.is_bound_to(&resource, 1_735_689_601_000));
    let observation_at_noon = 1_735_732_800_000;
    for (publication, expected_resolved) in [
        ("2025-01-01T11:59:59Z", true),
        ("2025-01-01T12:00:00Z", true),
        ("2025-01-01T12:00:01Z", false),
    ] {
        let offer_with_publication = offer.replace("2025-01-01T00:00:00Z", publication);
        let publication_index = ingest_offer_file(
            Partition::Aws,
            resource.region.clone(),
            offer_with_publication.as_bytes(),
        )?;
        let rates = StreamRates::resolve(
            &publication_index,
            &resource,
            "CW-STREAM-SKU",
            "CW-STREAM-SKU.T1.Update",
            &dimensions,
            observation_at_noon,
        );
        assert_eq!(
            rates.is_bound_to(&resource, observation_at_noon),
            expected_resolved,
            "publication={publication}"
        );
        if !expected_resolved {
            assert_eq!(rates, StreamRates::unresolved());
        }
    }

    for (sku, dimension, product_dimensions, time) in [
        (
            "caller-invented-sku",
            "CW-STREAM-SKU.T1.Update",
            dimensions.as_slice(),
            1_735_689_600_000,
        ),
        (
            "CW-STREAM-SKU",
            "caller-invented-dimension",
            dimensions.as_slice(),
            1_735_689_600_000,
        ),
        (
            "CW-STREAM-SKU",
            "CW-STREAM-SKU.T1.Update",
            [
                ("regionCode", "eu-west-1"),
                ("servicecode", "AmazonCloudWatch"),
            ]
            .as_slice(),
            1_735_689_600_000,
        ),
        (
            "CW-STREAM-SKU",
            "CW-STREAM-SKU.T1.Update",
            dimensions.as_slice(),
            1_735_776_000_000,
        ),
    ] {
        assert_eq!(
            StreamRates::resolve(&index, &resource, sku, dimension, product_dimensions, time),
            StreamRates::unresolved()
        );
    }
    Ok(())
}

#[test]
fn unused_stream_priced_on_proven_records() {
    assert_eq!(
        classify(
            CheckId::UnusedMetricStream,
            stream(Some(8), 1_000_000),
            policy(),
            rates(3_000_000),
        ),
        Classification::Priced {
            monthly_savings: 3_000_000_000
        }
    );
}

#[test]
fn stream_threshold_one_below_does_not_flag() {
    assert_eq!(
        classify(
            CheckId::UnusedMetricStream,
            stream(Some(8), 33_000),
            policy(),
            rates(3_000_000),
        ),
        Classification::BelowThreshold {
            monthly_cost: 99_000_000
        }
    );
}

#[test]
fn partial_thousand_rounds_up() {
    assert_eq!(
        classify(
            CheckId::UnusedMetricStream,
            stream(Some(8), 33_400),
            policy(),
            rates(3_000_000),
        ),
        Classification::Priced {
            monthly_savings: 102_000_000
        }
    );
}

#[test]
fn exact_lookbacks_are_active() {
    assert_eq!(
        classify(
            CheckId::DormantDashboard,
            dashboard(Some(90)),
            policy(),
            rates(3),
        ),
        Classification::NotEligible
    );
    assert_eq!(
        classify(
            CheckId::UnusedMetricStream,
            stream(Some(7), 1_000_000),
            policy(),
            rates(3_000_000),
        ),
        Classification::NotEligible
    );
}

#[test]
fn protection_and_retention_block_cleanup_guidance() {
    let protected = CloudWatchResourceEvidence {
        cleanup_protected_or_retained: Some(true),
        ..stream(Some(30), 1_000_000)
    };
    assert_eq!(
        classify(CheckId::UnusedMetricStream, protected, policy(), rates(3)),
        Classification::NotEligible
    );
    let retained = CloudWatchResourceEvidence {
        cleanup_protected_or_retained: Some(true),
        ..dashboard(Some(200))
    };
    assert_eq!(
        classify(CheckId::DormantDashboard, retained, policy(), rates(3)),
        Classification::NotEligible
    );
}

#[test]
fn missing_observations_are_not_assessed() {
    assert_eq!(
        classify(
            CheckId::DormantDashboard,
            dashboard(None),
            policy(),
            rates(3),
        ),
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );
    assert_eq!(
        classify(
            CheckId::UnusedMetricStream,
            stream(None, 1_000_000),
            policy(),
            rates(3),
        ),
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );
}

#[test]
fn missing_protection_status_is_not_assessed() {
    let unknown = CloudWatchResourceEvidence {
        cleanup_protected_or_retained: None,
        ..stream(Some(30), 1_000_000)
    };
    assert_eq!(
        classify(CheckId::UnusedMetricStream, unknown, policy(), rates(3)),
        Classification::NotAssessed(NotAssessedReason::MissingProtectionStatus)
    );
}

#[test]
fn missing_stream_record_quantity_is_not_assessed() {
    let missing = CloudWatchResourceEvidence {
        monthly_metric_records: None,
        ..stream(Some(8), 1_000_000)
    };
    assert_eq!(
        classify(
            CheckId::UnusedMetricStream,
            missing,
            policy(),
            rates(3_000_000),
        ),
        Classification::NotAssessed(NotAssessedReason::MissingRecordQuantity)
    );
}

#[test]
fn missing_rate_is_not_assessed_for_stream() {
    assert_eq!(
        classify(
            CheckId::UnusedMetricStream,
            stream(Some(8), 1_000_000),
            policy(),
            StreamRates::unresolved(),
        ),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
}

#[test]
fn missing_rate_does_not_block_dashboard_hygiene() {
    assert_eq!(
        classify(
            CheckId::DormantDashboard,
            dashboard(Some(200)),
            policy(),
            StreamRates::unresolved(),
        ),
        Classification::UnpricedHygiene
    );
}

#[test]
fn negative_quantities_and_rates_are_not_assessed() {
    for (evidence, rates, expected) in [
        (
            dashboard(Some(-1)),
            rates(3),
            NotAssessedReason::InvalidQuantity,
        ),
        (
            stream(Some(-1), 1_000_000),
            rates(3),
            NotAssessedReason::InvalidQuantity,
        ),
        (
            stream(Some(8), -1),
            rates(3),
            NotAssessedReason::InvalidQuantity,
        ),
        (
            stream(Some(8), 1_000_000),
            rates(-3),
            NotAssessedReason::InvalidRate,
        ),
    ] {
        let check = if evidence.resource_kind == ResourceKind::Dashboard {
            CheckId::DormantDashboard
        } else {
            CheckId::UnusedMetricStream
        };
        assert_eq!(
            classify(check, evidence, policy(), rates),
            Classification::NotAssessed(expected)
        );
    }
}

#[test]
fn invalid_policy_is_not_assessed() {
    let p = CloudWatchPolicy {
        dashboard_lookback_days: 0,
        stream_lookback_days: 0,
        stream_flag_threshold: 0,
    };
    assert_eq!(
        classify(CheckId::DormantDashboard, dashboard(Some(200)), p, rates(3)),
        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    );
    assert_eq!(
        classify(
            CheckId::UnusedMetricStream,
            stream(Some(8), 1_000_000),
            p,
            rates(3_000_000),
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    );
}

#[test]
fn overflow_is_not_assessed_not_panicked() {
    assert_eq!(
        classify(
            CheckId::UnusedMetricStream,
            stream(Some(8), i128::MAX),
            policy(),
            rates(i128::MAX),
        ),
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
}

#[test]
fn dormant_dashboard_never_produces_a_priced_claim() {
    for days in [Some(91), Some(1_000), Some(100_000)] {
        assert_eq!(
            classify(
                CheckId::DormantDashboard,
                dashboard(days),
                policy(),
                rates(3),
            ),
            Classification::UnpricedHygiene
        );
    }
}

#[test]
fn zero_records_are_below_threshold_not_priced() {
    assert_eq!(
        classify(
            CheckId::UnusedMetricStream,
            stream(Some(8), 0),
            policy(),
            rates(3),
        ),
        Classification::BelowThreshold { monthly_cost: 0 }
    );
}
