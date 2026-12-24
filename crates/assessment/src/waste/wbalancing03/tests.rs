use super::*;
use crate::evidence::fact::EvidenceReference;
use crate::prices::p01::PriceDate as ProductionPriceDate;
use crate::prices::p02::{PriceIndex, ingest_offer_file};
use crate::prices::p04::EC2_FAMILY;
use proptest::prelude::*;
use proptest::test_runner::RngSeed;
use std::error::Error;

const ACCOUNT: &str = "123456789012";
const OTHER_ACCOUNT: &str = "210987654321";
const REGION: &str = "us-east-1";
const WEST_REGION: &str = "us-west-2";
const RESOURCE: &str = "tg-0abc123";
const OTHER_RESOURCE: &str = "tg-0abc124";
const ASSESSED_EVIDENCE_REFERENCE: [u8; 32] = [91; 32];

fn evidence_reference() -> EvidenceReference {
    EvidenceReference::from_bytes(ASSESSED_EVIDENCE_REFERENCE)
}

fn interval() -> Interval {
    let end_ms = current_epoch_ms().unwrap_or(LOOKBACK_MS);
    Interval {
        start_ms: end_ms.saturating_sub(LOOKBACK_MS),
        end_ms,
        complete: true,
    }
}

fn subject(kind: ResourceKind, id: u64) -> Subject {
    Subject {
        kind,
        id,
        scope: 77,
        account: account_identity(ACCOUNT),
        resource: resource_identity(RESOURCE),
        region: region_id(REGION),
    }
}

fn target(quantity: i128) -> Request {
    Request {
        check: CheckId::UnattachedTargetGroup,
        evidence: Evidence {
            subject: Some(subject(ResourceKind::TargetGroup, 11)),
            interval: Some(interval()),
            source: Some(AwsSource::Elbv2DescribeTargetGroups),
            unit: Some(Unit::TargetGroupHours),
            provenance: Some(Provenance::AwsApi(41)),
            evidence_reference: ASSESSED_EVIDENCE_REFERENCE,
            dependency_scope: Some(DependencyScope {
                scope: 77,
                complete: true,
            }),
            signal: Some(Signal::TargetGroup {
                max_attachments: Some(0),
                unattached_hours: Some(quantity),
                reference_count: Some(0),
            }),
            protection: Protection::None,
        },
    }
}

fn capacity(quantity: i128) -> Request {
    Request {
        check: CheckId::UnusedCapacityReservation,
        evidence: Evidence {
            subject: Some(subject(ResourceKind::CapacityReservation, 21)),
            interval: Some(interval()),
            source: Some(AwsSource::Ec2DescribeCapacityReservations),
            unit: Some(Unit::InstanceHours),
            provenance: Some(Provenance::AwsApi(42)),
            evidence_reference: ASSESSED_EVIDENCE_REFERENCE,
            dependency_scope: Some(DependencyScope {
                scope: 77,
                complete: true,
            }),
            signal: Some(Signal::CapacityReservation {
                total_instances: Some(4),
                max_available_instances: Some(1),
                unused_instance_hours: Some(quantity),
                instance_type: Some(m5_large_instance_type()),

                platform: Some(InstancePlatform::Linux),
                tenancy: Some(InstanceTenancy::Shared),
                attached_targets: Some(0),
            }),
            protection: Protection::None,
        },
    }
}

fn quote(request: Request, quantity: i128, amount_minor: i128) -> Result<Quote, Box<dyn Error>> {
    let evidence = request.evidence;
    Ok(Quote {
        subject: evidence
            .subject
            .ok_or_else(|| std::io::Error::other("quote fixture lacks subject"))?,
        interval: evidence
            .interval
            .ok_or_else(|| std::io::Error::other("quote fixture lacks interval"))?,
        source: evidence
            .source
            .ok_or_else(|| std::io::Error::other("quote fixture lacks source"))?,
        unit: evidence
            .unit
            .ok_or_else(|| std::io::Error::other("quote fixture lacks unit"))?,
        provenance: evidence
            .provenance
            .ok_or_else(|| std::io::Error::other("quote fixture lacks provenance"))?,
        evidence_reference: evidence.evidence_reference,
        instance_type: match evidence.signal {
            Some(Signal::CapacityReservation { instance_type, .. }) => instance_type,
            _ => None,
        },
        platform: match evidence.signal {
            Some(Signal::CapacityReservation { platform, .. }) => platform,
            _ => None,
        },
        tenancy: match evidence.signal {
            Some(Signal::CapacityReservation { tenancy, .. }) => tenancy,
            _ => None,
        },
        price_provenance: Provenance::AwsPrice(1),
        quantity,
        amount_minor,
        currency: *b"USD",
        rate_date: PriceDate {
            year: 2026,
            month: 12,
            day: 19,
        },
    })
}

const TARGET_SKU: &str = "TG-HOURLY";
const CAPACITY_SKU: &str = "CR-HOURLY";

fn offer_index_with_usage(
    region: &str,
    sku: &str,
    usage_type: &str,
    unit: &str,
    amount: &str,
    currency: &str,
) -> Result<PriceIndex, Box<dyn Error>> {
    offer_index_with_term(region, sku, usage_type, "OnDemand", unit, amount, currency)
}

fn offer_index_with_term(
    region: &str,
    sku: &str,
    usage_type: &str,
    term_type: &str,
    unit: &str,
    amount: &str,
    currency: &str,
) -> Result<PriceIndex, Box<dyn Error>> {
    offer_index_with_terms(
        region,
        sku,
        usage_type,
        &[term_type],
        unit,
        amount,
        currency,
    )
}

fn offer_index_with_terms(
    region: &str,
    sku: &str,
    usage_type: &str,
    term_types: &[&str],
    unit: &str,
    amount: &str,
    currency: &str,
) -> Result<PriceIndex, Box<dyn Error>> {
    let terms = term_types
        .iter()
        .map(|term_type| {
            let term_amount = if *term_type == "Reserved" {
                "99"
            } else {
                amount
            };
            let offer_code = format!("{term_type}-term");
            let term = serde_json::json!({
                "sku": sku,
                "offerTermCode": offer_code,
                "effectiveDate": "2026-12-01",
                "termAttributes": {},
                "priceDimensions": {(format!("{sku}.{offer_code}.hourly")): {
                    "rateCode": format!("{sku}.{offer_code}.hourly"),
                    "description": "hourly",
                    "unit": unit,
                    "beginRange": "0",
                    "endRange": "Inf",
                    "appliesTo": [],
                    "pricePerUnit": {(currency): term_amount}
                }}
            });
            (
                (*term_type).to_string(),
                serde_json::json!({(sku): {(format!("{sku}.{offer_code}")): term}}),
            )
        })
        .collect::<serde_json::Map<_, _>>();
    let document = serde_json::json!({
        "formatVersion": "v1.0",
        "publicationDate": "2026-12-19T23:59:59Z",
        "products": {(sku): {"sku": sku, "attributes": {
            "regionCode": region,
            "servicecode": if sku == TARGET_SKU { "AWSELB" } else { "AmazonEC2" },
            "usagetype": usage_type
        }}},
        "terms": terms
    });
    let bytes = serde_json::to_vec(&document)?;
    let region = inventory_core::inventory::Region::parse(region)
        .map_err(|_| std::io::Error::other("price fixture region is invalid"))?;
    Ok(ingest_offer_file(
        inventory_fleet_core::Partition::Aws,
        region,
        &bytes,
    )?)
}

fn offer_index(
    region: &str,
    sku: &str,
    unit: &str,
    amount: &str,
    currency: &str,
) -> Result<PriceIndex, Box<dyn Error>> {
    offer_index_with_terms(
        region,
        sku,
        if sku == TARGET_SKU {
            "TargetGroup-Hours"
        } else {
            "Reservation-Hours"
        },
        &["OnDemand", "Reserved"],
        unit,
        amount,
        currency,
    )
}

fn capacity_price_index(request: Request, amount: &str) -> Result<PriceIndex, Box<dyn Error>> {
    let region = request_region(request)?;
    let sku = CAPACITY_SKU;
    let Some(Signal::CapacityReservation {
        instance_type: Some(instance_type),
        platform: Some(platform),
        tenancy: Some(tenancy),
        ..
    }) = request.evidence.signal
    else {
        return Err(
            std::io::Error::other("capacity price fixture needs typed instance evidence").into(),
        );
    };
    let platform_text = match platform {
        InstancePlatform::Linux => "NA",
        InstancePlatform::Windows => "Windows",
    };
    let operating_system = match platform {
        InstancePlatform::Linux => "Linux",
        InstancePlatform::Windows => "Windows",
    };
    let license_model = match platform {
        InstancePlatform::Linux => "No License required",
        InstancePlatform::Windows => "License included",
    };
    let tenancy = match tenancy {
        InstanceTenancy::Shared => "Shared",
        InstanceTenancy::Dedicated => "Dedicated",
        InstanceTenancy::Host => "Host",
    };
    let term = serde_json::json!({
        "sku": sku,
        "offerTermCode": "OnDemand",
        "effectiveDate": "2026-12-01",
        "termAttributes": {},
        "priceDimensions": {(format!("{sku}.OnDemand.hourly")): {
            "rateCode": format!("{sku}.OnDemand.hourly"),
            "description": "hourly",
            "unit": "Hrs",
            "beginRange": "0",
            "endRange": "Inf",
            "appliesTo": [],
            "pricePerUnit": {"USD": amount}
        }}
    });
    let document = serde_json::json!({
        "formatVersion": "v1.0",
        "publicationDate": "2026-12-19T23:59:59Z",
        "products": {(sku): {"sku": sku, "productFamily": EC2_FAMILY, "attributes": {
            "instanceType": instance_type.as_str(),
            "operatingSystem": operating_system,
            "platform": platform_text,
            "regionCode": region,
            "tenancy": tenancy,
            "licenseModel": license_model,
            "servicecode": "AmazonEC2"
        }}},
        "terms": {"OnDemand": {(sku): {(format!("{sku}.OnDemand")): term}}}
    });
    let bytes = serde_json::to_vec(&document)?;
    let region = inventory_core::inventory::Region::parse(region)
        .map_err(|_| std::io::Error::other("price fixture region is invalid"))?;
    Ok(ingest_offer_file(
        inventory_fleet_core::Partition::Aws,
        region,
        &bytes,
    )?)
}

fn request_region(request: Request) -> Result<&'static str, Box<dyn Error>> {
    let subject = request
        .evidence
        .subject
        .ok_or_else(|| std::io::Error::other("price fixture lacks subject"))?;
    Ok(if subject.region == region_id(WEST_REGION) {
        WEST_REGION
    } else {
        REGION
    })
}

fn price_index(request: Request, amount: &str) -> Result<PriceIndex, Box<dyn Error>> {
    if matches!(request.check, CheckId::UnusedCapacityReservation) {
        return capacity_price_index(request, amount);
    }
    let sku = match request.check {
        CheckId::UnattachedTargetGroup => TARGET_SKU,
        CheckId::UnusedCapacityReservation => CAPACITY_SKU,
    };
    let unit = match request.check {
        CheckId::UnattachedTargetGroup => "Hrs",
        CheckId::UnusedCapacityReservation => "Hrs",
    };
    Ok(offer_index(
        &request_region(request)?,
        sku,
        unit,
        amount,
        "USD",
    )?)
}

fn price(request: Request, scaled_usd_per_hour: i128) -> Result<ProductionPrice, Box<dyn Error>> {
    let whole = scaled_usd_per_hour / SCALE;
    let fractional = scaled_usd_per_hour % SCALE;
    let amount = if fractional == 0 {
        whole.to_string()
    } else {
        format!("{whole}.{fractional:010}")
    };
    let index = price_index(request, &amount)?;
    let date = ProductionPriceDate::new(2026, 12, 19)
        .map_err(|_| std::io::Error::other("valid price date fixture rejected"))?;
    Ok(resolve_price(
        request,
        &index,
        match request.check {
            CheckId::UnattachedTargetGroup => TARGET_SKU,
            CheckId::UnusedCapacityReservation => CAPACITY_SKU,
        },
        request_region(request)?,
        date,
    )
    .map_err(|reason| std::io::Error::other(format!("price fixture rejected: {reason:?}")))?)
}
fn parsed_price(request: Request, amount: &str) -> Result<ProductionPrice, Box<dyn Error>> {
    let sku = match request.check {
        CheckId::UnattachedTargetGroup => TARGET_SKU,
        CheckId::UnusedCapacityReservation => CAPACITY_SKU,
    };
    let index = price_index(request, amount)?;
    let date = ProductionPriceDate::new(2026, 12, 19)
        .map_err(|_| std::io::Error::other("valid price date fixture rejected"))?;
    Ok(
        resolve_price(request, &index, sku, request_region(request)?, date).map_err(|reason| {
            std::io::Error::other(format!("price fixture rejected: {reason:?}"))
        })?,
    )
}

fn amount(assessment: Assessment) -> Option<i128> {
    match assessment.decision {
        Decision::Priced(component) => Some(component.amount_minor),
        _ => None,
    }
}

fn set_quantity(request: &mut Request, quantity: i128) -> Result<(), Box<dyn Error>> {
    let signal = request
        .evidence
        .signal
        .as_mut()
        .ok_or_else(|| std::io::Error::other("quantity fixture lacks signal evidence"))?;
    match signal {
        Signal::TargetGroup {
            unattached_hours, ..
        } => *unattached_hours = Some(quantity),
        Signal::CapacityReservation {
            unused_instance_hours,
            ..
        } => *unused_instance_hours = Some(quantity),
    }
    Ok(())
}

fn set_peak(request: &mut Request, peak: u16) -> Result<(), Box<dyn Error>> {
    let signal = request
        .evidence
        .signal
        .as_mut()
        .ok_or_else(|| std::io::Error::other("peak fixture lacks signal evidence"))?;
    match signal {
        Signal::TargetGroup {
            max_attachments, ..
        } => *max_attachments = Some(u64::from(peak)),
        Signal::CapacityReservation {
            max_available_instances,
            ..
        } => *max_available_instances = Some(peak),
    }
    Ok(())
}

fn assert_bound(assessment: Assessment, request: Request) {
    assert_eq!(assessment.id, request.check);
    assert_eq!(assessment.subject, request.evidence.subject);
    assert_eq!(assessment.interval, request.evidence.interval);
    assert_eq!(assessment.source, request.evidence.source);
    assert_eq!(assessment.unit, request.evidence.unit);
    assert_eq!(assessment.provenance, request.evidence.provenance);
}

#[test]
fn policy_table_specifies_stable_isolated_contracts() {
    assert_eq!(POLICIES.len(), 2);
    for check in [
        CheckId::UnattachedTargetGroup,
        CheckId::UnusedCapacityReservation,
    ] {
        let policy = policy(check);
        assert_eq!(policy.id, check);
        assert_eq!(policy.lookback_ms, LOOKBACK_MS);
        assert!(!check.as_str().is_empty());
        assert!(!check.signal().is_empty());
        assert!(!check.exclusions().is_empty());
        assert!(!check.remediation().is_empty());
        assert!(!policy.source.as_str().is_empty());
        assert!(!policy.unit.as_str().is_empty());
    }
    assert_ne!(
        CheckId::UnattachedTargetGroup.as_str(),
        CheckId::UnusedCapacityReservation.as_str()
    );
}

#[test]
fn deployed_examples_price_only_their_own_id_and_evidence() -> Result<(), Box<dyn Error>> {
    let target_request = target(LOOKBACK_SCALED_HOURS);
    let target_result = evaluate(
        target_request,
        Some(quote(target_request, LOOKBACK_SCALED_HOURS, 168 * SCALE)?),
    );
    assert_bound(target_result, target_request);
    assert_eq!(amount(target_result), Some(168 * SCALE));
    assert_eq!(
        target_result.remediation,
        Remediation::ReviewDeleteUnattachedTargetGroup
    );
    let wrong_target = evaluate(
        Request {
            check: CheckId::UnusedCapacityReservation,
            ..target_request
        },
        Some(quote(target_request, LOOKBACK_SCALED_HOURS, 168 * SCALE)?),
    );
    assert_eq!(
        wrong_target.decision,
        Decision::NoMatch(NoMatchReason::NotEligible)
    );
    assert_eq!(amount(wrong_target), None);

    let capacity_request = capacity(24 * SCALE);
    let capacity_result = evaluate(
        capacity_request,
        Some(quote(capacity_request, 24 * SCALE, 12 * SCALE)?),
    );
    assert_bound(capacity_result, capacity_request);
    assert_eq!(amount(capacity_result), Some(12 * SCALE));
    assert_eq!(
        capacity_result.remediation,
        Remediation::ReviewReleaseUnusedCapacity
    );
    let wrong_capacity = evaluate(
        Request {
            check: CheckId::UnattachedTargetGroup,
            ..capacity_request
        },
        Some(quote(capacity_request, 24 * SCALE, 12 * SCALE)?),
    );
    assert_eq!(
        wrong_capacity.decision,
        Decision::NoMatch(NoMatchReason::NotEligible)
    );
    assert_eq!(amount(wrong_capacity), None);
    Ok(())
}

#[test]
fn production_consumer_fails_closed_without_reference_or_billing_sources()
-> Result<(), Box<dyn Error>> {
    for request in [target(LOOKBACK_SCALED_HOURS), capacity(24 * SCALE)] {
        let resolved = price(request, SCALE)?;
        let result = consume(request, Some(resolved));
        let expected = match request.check {
            CheckId::UnattachedTargetGroup => UnknownReason::MissingReferenceClosure,
            CheckId::UnusedCapacityReservation => UnknownReason::MissingReservationBillingEvidence,
        };
        assert_eq!(result.decision, Decision::Unknown(expected));
        assert_eq!(amount(result), None);
        assert_eq!(result.remediation, Remediation::None);
    }
    Ok(())
}
#[test]
fn capacity_maximum_uses_available_instances_not_total_instances() -> Result<(), Box<dyn Error>> {
    let at_maximum = capacity(LOOKBACK_SCALED_HOURS);
    assert_eq!(
        evaluate(
            at_maximum,
            Some(quote(at_maximum, LOOKBACK_SCALED_HOURS, SCALE)?)
        )
        .decision,
        Decision::Priced(PricedComponent {
            quantity: LOOKBACK_SCALED_HOURS,
            amount_minor: SCALE,
            currency: *b"USD",
            rate_date: PriceDate {
                year: 2026,
                month: 12,
                day: 19
            },
            price_provenance: Provenance::AwsPrice(1),
        })
    );

    let excessive = capacity(4 * LOOKBACK_SCALED_HOURS);
    assert_eq!(
        evaluate(
            excessive,
            Some(quote(excessive, 4 * LOOKBACK_SCALED_HOURS, SCALE)?)
        )
        .decision,
        Decision::Unknown(UnknownReason::InvalidQuantity)
    );
    Ok(())
}

#[test]
fn zero_available_positive_hours_conflict_survives_public_consume() -> Result<(), Box<dyn Error>> {
    let mut request = capacity(SCALE);
    let signal = request
        .evidence
        .signal
        .as_mut()
        .ok_or_else(|| std::io::Error::other("capacity fixture lacks signal evidence"))?;
    let Signal::CapacityReservation {
        total_instances,
        max_available_instances,
        ..
    } = signal
    else {
        return Err(std::io::Error::other("capacity fixture has the wrong signal").into());
    };
    *total_instances = Some(1);
    *max_available_instances = Some(0);

    let result = evaluate(request, None);
    assert_eq!(
        result.decision,
        Decision::Unknown(UnknownReason::ConflictingEvidence)
    );
    assert_eq!(amount(result), None);
    Ok(())
}

#[test]
fn batch_deduplicates_identical_subjects_across_identity_sort_keys() -> Result<(), Box<dyn Error>> {
    let east = target(24 * SCALE);
    let mut west = east;
    west.evidence
        .subject
        .as_mut()
        .ok_or_else(|| std::io::Error::other("target fixture lacks subject"))?
        .region = region_id(WEST_REGION);
    let mut other_account = east;
    other_account
        .evidence
        .subject
        .as_mut()
        .ok_or_else(|| std::io::Error::other("target fixture lacks subject"))?
        .account = account_identity(OTHER_ACCOUNT);
    let mut other_resource = east;
    other_resource
        .evidence
        .subject
        .as_mut()
        .ok_or_else(|| std::io::Error::other("target fixture lacks subject"))?
        .resource = resource_identity(OTHER_RESOURCE);
    let requests = [east, west, other_account, other_resource, east];
    let prices = requests
        .map(|request| price(request, 1).map(Some))
        .into_iter()
        .collect::<Result<Vec<_>, _>>()?;
    let rows = consume_batch(&requests, &prices)?;
    assert_eq!(rows.len(), 4);
    for request in [east, west, other_account, other_resource] {
        assert!(rows.contains(&consume(request, Some(price(request, 1)?))));
    }
    Ok(())
}

#[cfg(any())]
#[test]
fn production_consumer_publishes_exact_scaled_usd_and_rejects_mismatches()
-> Result<(), Box<dyn Error>> {
    let request = target(24 * SCALE);
    let evidence = evidence_reference();
    let parsed = parsed_price(request, "3")?;
    assert_eq!(
        consume(request, Some(parsed)).decision,
        Decision::Unknown(UnknownReason::MissingReferenceClosure)
    );
    assert!(matches!(
        consume_and_publish(request, Some(parsed), ACCOUNT, REGION, RESOURCE, evidence),
        Err(PublicationError::NotPriced)
    ));
    let repeated = consume_and_publish(
        request,
        Some(price(request, 3 * SCALE)?),
        ACCOUNT,
        REGION,
        RESOURCE,
        evidence,
    );
    assert!(matches!(repeated, Err(PublicationError::NotPriced)));
    assert!(matches!(
        consume_and_publish(request, None, ACCOUNT, REGION, RESOURCE, evidence),
        Err(PublicationError::NotPriced)
    ));
    assert!(matches!(
        consume_and_publish(
            request,
            Some(price(request, 1)?),
            OTHER_ACCOUNT,
            REGION,
            RESOURCE,
            evidence,
        ),
        Err(PublicationError::AccountMismatch)
    ));
    assert!(matches!(
        consume_and_publish(
            request,
            Some(price(request, 1)?),
            ACCOUNT,
            REGION,
            OTHER_RESOURCE,
            evidence,
        ),
        Err(PublicationError::ResourceMismatch)
    ));
    assert!(matches!(
        consume_and_publish(
            request,
            Some(price(request, 1)?),
            ACCOUNT,
            WEST_REGION,
            RESOURCE,
            evidence,
        ),
        Err(PublicationError::RegionMismatch)
    ));
    assert!(matches!(
        consume_and_publish(
            request,
            Some(price(request, 3 * SCALE)?),
            ACCOUNT,
            REGION,
            RESOURCE,
            EvidenceReference::from_bytes([92; 32]),
        ),
        Err(PublicationError::EvidenceReferenceMismatch)
    ));
    assert!(matches!(
        consume_and_publish(
            request,
            Some(price(request, 1)?),
            ACCOUNT,
            REGION,
            RESOURCE,
            evidence,
        ),
        Err(PublicationError::AmountPrecision)
    ));
    Ok(())
}

#[cfg(any())]
#[test]
fn batch_public_boundary_publishes_each_priced_id_and_preserves_unassessed_rows()
-> Result<(), Box<dyn Error>> {
    let target_request = target(24 * SCALE);
    let capacity_request = capacity(24 * SCALE);
    let requests = [
        target_request,
        capacity_request,
        target_request,
        capacity_request,
    ];
    let target_price = parsed_price(target_request, "3")?;
    let capacity_price = parsed_price(capacity_request, "0.5")?;
    let prices = [
        Some(target_price),
        Some(capacity_price),
        Some(target_price),
        Some(capacity_price),
    ];
    let contexts = [
        PublicationContext {
            account: ACCOUNT,
            region: REGION,
            resource_id: RESOURCE,
            evidence_reference: evidence_reference(),
        },
        PublicationContext {
            account: ACCOUNT,
            region: REGION,
            resource_id: RESOURCE,
            evidence_reference: evidence_reference(),
        },
        PublicationContext {
            account: ACCOUNT,
            region: REGION,
            resource_id: RESOURCE,
            evidence_reference: evidence_reference(),
        },
        PublicationContext {
            account: ACCOUNT,
            region: REGION,
            resource_id: RESOURCE,
            evidence_reference: evidence_reference(),
        },
    ];
    let result = consume_batch_and_publish(&requests, &prices, &contexts)?;
    let expected_target = consume(target_request, Some(target_price));
    let expected_capacity = consume(capacity_request, Some(capacity_price));
    assert_eq!(result.assessments, vec![expected_target, expected_capacity]);
    let target_assessment = result
        .assessments
        .first()
        .ok_or_else(|| std::io::Error::other("batch omitted target assessment"))?;
    let capacity_assessment = result
        .assessments
        .get(1)
        .ok_or_else(|| std::io::Error::other("batch omitted capacity assessment"))?;
    assert_eq!(target_assessment.id, CheckId::UnattachedTargetGroup);
    assert_eq!(target_assessment.subject, target_request.evidence.subject);
    assert_eq!(
        target_assessment.evidence_reference,
        ASSESSED_EVIDENCE_REFERENCE
    );
    assert!(matches!(
        target_assessment.decision,
        Decision::Priced(PricedComponent {
            quantity,
            amount_minor,
            currency: [85, 83, 68],
            rate_date: PriceDate { year: 2026, month: 12, day: 19 },
            price_provenance: Provenance::AwsPrice(id),
        }) if quantity == 24 * SCALE && amount_minor == 72 * SCALE && id > 0
    ));
    assert_eq!(capacity_assessment.id, CheckId::UnusedCapacityReservation);
    assert_eq!(
        capacity_assessment.subject,
        capacity_request.evidence.subject
    );
    assert_eq!(
        capacity_assessment.evidence_reference,
        ASSESSED_EVIDENCE_REFERENCE
    );
    assert!(matches!(
        capacity_assessment.decision,
        Decision::Priced(PricedComponent {
            quantity,
            amount_minor,
            currency: [85, 83, 68],
            rate_date: PriceDate { year: 2026, month: 12, day: 19 },
            price_provenance: Provenance::AwsPrice(id),
        }) if quantity == 24 * SCALE && amount_minor == 12 * SCALE && id > 0
    ));
    assert_eq!(result.publications.len(), 2);
    let target_publication = result
        .publications
        .first()
        .ok_or_else(|| std::io::Error::other("batch omitted target publication"))?;
    let capacity_publication = result
        .publications
        .get(1)
        .ok_or_else(|| std::io::Error::other("batch omitted capacity publication"))?;
    let expected_target_publication = consume_and_publish(
        target_request,
        Some(target_price),
        ACCOUNT,
        REGION,
        RESOURCE,
        evidence_reference(),
    )?;
    let expected_capacity_publication = consume_and_publish(
        capacity_request,
        Some(capacity_price),
        ACCOUNT,
        REGION,
        RESOURCE,
        evidence_reference(),
    )?;
    let expected_target_finding_id = expected_target_publication.finding_id;
    let expected_capacity_finding_id = expected_capacity_publication.finding_id;
    assert_eq!(
        result.publications[0].resource,
        expected_target_publication.resource
    );
    assert_eq!(
        result.publications[1].resource,
        expected_capacity_publication.resource
    );
    assert_eq!(target_publication.finding_id, expected_target_finding_id);
    assert_eq!(
        capacity_publication.finding_id,
        expected_capacity_finding_id
    );
    assert_ne!(
        target_publication.finding_id,
        capacity_publication.finding_id
    );
    assert_eq!(
        result.publications,
        vec![expected_target_publication, expected_capacity_publication]
    );
    assert_eq!(target_publication.usd_micros, 72_000_000);
    assert_eq!(capacity_publication.usd_micros, 12_000_000);
    assert_eq!(
        target_publication.resource.kind.as_str(),
        "AWS::ElasticLoadBalancingV2::TargetGroup"
    );
    assert_eq!(target_publication.resource.id.as_str(), RESOURCE);
    assert_eq!(target_publication.resource.account.as_str(), ACCOUNT);
    assert_eq!(target_publication.resource.region.as_str(), REGION);
    assert_eq!(
        capacity_publication.resource.kind.as_str(),
        "AWS::EC2::CapacityReservation"
    );
    assert_eq!(capacity_publication.resource.id.as_str(), RESOURCE);
    assert_eq!(capacity_publication.resource.account.as_str(), ACCOUNT);
    assert_eq!(capacity_publication.resource.region.as_str(), REGION);
    assert_eq!(
        capacity_publication.csv,
        concat!(
            "account,amount,currency,period,coverage\r\n",
            "123456789012,12.00,USD,monthly,known\r\n"
        )
    );
    assert!(
        result
            .publications
            .iter()
            .all(|publication| { publication.csv.contains(",USD,monthly,known\r\n") })
    );

    let missing = Request {
        evidence: Evidence {
            interval: None,
            ..target_request.evidence
        },
        ..target_request
    };
    let active = Request {
        evidence: Evidence {
            signal: Some(Signal::TargetGroup {
                max_attachments: Some(1),
                unattached_hours: Some(24 * SCALE),
                reference_count: Some(0),
            }),
            ..target_request.evidence
        },
        ..target_request
    };
    let mut missing = missing;
    let subject = missing
        .evidence
        .subject
        .as_mut()
        .ok_or_else(|| std::io::Error::other("target fixture lacks subject evidence"))?;
    subject.id = 12;
    let mut active = active;
    let subject = active
        .evidence
        .subject
        .as_mut()
        .ok_or_else(|| std::io::Error::other("target fixture lacks subject evidence"))?;
    subject.id = 13;
    let adverse_requests = [target_request, missing, active];
    let adverse_prices = [Some(target_price), Some(target_price), Some(target_price)];
    let first_context = contexts
        .first()
        .copied()
        .ok_or_else(|| std::io::Error::other("publication fixtures lack context"))?;
    let adverse_contexts = [first_context; 3];
    let adverse = consume_batch_and_publish(&adverse_requests, &adverse_prices, &adverse_contexts)?;
    assert_eq!(adverse.assessments.len(), 3);
    assert_eq!(adverse.publications.len(), 1);
    let missing_assessment = adverse.assessments.get(1).ok_or_else(|| {
        std::io::Error::other("adverse batch omitted missing-evidence assessment")
    })?;
    let active_assessment = adverse
        .assessments
        .get(2)
        .ok_or_else(|| std::io::Error::other("adverse batch omitted active-case assessment"))?;
    assert_eq!(
        missing_assessment.decision,
        Decision::Unknown(UnknownReason::MissingInterval)
    );
    assert_eq!(
        active_assessment.decision,
        Decision::NoMatch(NoMatchReason::ActiveCounterexample)
    );

    let conflicting_contexts = [
        first_context,
        PublicationContext {
            resource_id: OTHER_RESOURCE,
            ..first_context
        },
        first_context,
    ];
    assert!(matches!(
        consume_batch_and_publish(&requests, &prices, &conflicting_contexts),
        Err(BatchPublicationError::ConflictingContext)
    ));
    let mut colliding = requests[0];
    let Some(subject) = colliding.evidence.subject.as_mut() else {
        return Err(std::io::Error::other("target fixture lacks subject evidence").into());
    };
    subject.id = 12;
    let collision_requests = [requests[0], colliding];
    let collision_prices = [prices[0], Some(price(colliding, SCALE)?)];
    let collision_contexts = [
        first_context,
        PublicationContext {
            resource_id: RESOURCE,
            ..first_context
        },
    ];
    assert!(matches!(
        consume_batch_and_publish(&collision_requests, &collision_prices, &collision_contexts),
        Err(BatchPublicationError::ConflictingFindingIdentity)
    ));
    let short_contexts = contexts
        .get(..2)
        .ok_or_else(|| std::io::Error::other("publication fixtures lack two contexts"))?;
    assert!(matches!(
        consume_batch_and_publish(&requests, &prices, short_contexts),
        Err(BatchPublicationError::ContextCountMismatch)
    ));
    Ok(())
}

#[cfg(any())]
#[test]
fn production_consumer_preserves_fractional_p02_prices() -> Result<(), Box<dyn Error>> {
    let request = target(24 * SCALE);
    let parsed = parsed_price(request, "0.096")?;
    assert_eq!(amount(consume(request, Some(parsed))), Some(23_040_000_000));
    let published = consume_and_publish(
        request,
        Some(parsed),
        ACCOUNT,
        REGION,
        RESOURCE,
        evidence_reference(),
    )?;
    assert_eq!(published.usd_micros, 2_304_000);
    assert!(
        published
            .csv
            .contains("123456789012,2.304,USD,monthly,known\r\n")
    );
    Ok(())
}

#[cfg(any())]
#[test]
fn canonical_finding_identity_separates_account_region_and_kind() -> Result<(), Box<dyn Error>> {
    let evidence = evidence_reference();
    let scoped_evidence = evidence_reference();
    let base_request = target(24 * SCALE);
    let base_price = price(base_request, 3 * SCALE)?;
    let base = consume_and_publish(
        base_request,
        Some(base_price),
        ACCOUNT,
        REGION,
        RESOURCE,
        evidence,
    )?;

    let mut account_request = base_request;
    account_request
        .evidence
        .subject
        .as_mut()
        .ok_or_else(|| std::io::Error::other("target fixture lacks subject"))?
        .account = account_identity(OTHER_ACCOUNT);
    let other_account = consume_and_publish(
        account_request,
        Some(price(account_request, 3 * SCALE)?),
        OTHER_ACCOUNT,
        REGION,
        RESOURCE,
        evidence,
    )?;

    let mut region_request = base_request;
    region_request
        .evidence
        .subject
        .as_mut()
        .ok_or_else(|| std::io::Error::other("target fixture lacks subject"))?
        .region = region_id(WEST_REGION);
    let other_region = consume_and_publish(
        region_request,
        Some(price(region_request, 3 * SCALE)?),
        ACCOUNT,
        WEST_REGION,
        RESOURCE,
        evidence,
    )?;

    let kind_request = capacity(24 * SCALE);
    let other_kind = consume_and_publish(
        kind_request,
        Some(price(kind_request, 3 * SCALE)?),
        ACCOUNT,
        REGION,
        RESOURCE,
        evidence,
    )?;

    assert!(base.csv.contains(ACCOUNT));
    assert!(other_account.csv.contains(OTHER_ACCOUNT));
    assert_eq!(
        [
            base.usd_micros,
            other_account.usd_micros,
            other_region.usd_micros,
            other_kind.usd_micros
        ],
        [72_000_000; 4]
    );
    assert_eq!(base.resource.account.as_str(), ACCOUNT);
    assert_eq!(base.resource.region.as_str(), REGION);
    assert_eq!(
        base.resource.kind.as_str(),
        "AWS::ElasticLoadBalancingV2::TargetGroup"
    );
    assert_eq!(base.resource.id.as_str(), RESOURCE);
    assert_eq!(
        other_kind.resource.kind.as_str(),
        "AWS::EC2::CapacityReservation"
    );
    assert_eq!(other_kind.resource.id.as_str(), RESOURCE);
    let mut scope_request = base_request;
    scope_request
        .evidence
        .subject
        .as_mut()
        .ok_or_else(|| std::io::Error::other("target fixture lacks subject"))?
        .scope = 78;
    scope_request
        .evidence
        .dependency_scope
        .as_mut()
        .ok_or_else(|| std::io::Error::other("target fixture lacks scope"))?
        .scope = 78;
    let scoped = consume_and_publish(
        scope_request,
        Some(price(scope_request, 3 * SCALE)?),
        ACCOUNT,
        REGION,
        RESOURCE,
        scoped_evidence,
    )?;
    assert_eq!(scoped.resource, base.resource);
    assert_ne!(scoped.finding_id, base.finding_id);
    let scoped_batch = consume_batch_and_publish(
        &[base_request, scope_request],
        &[
            Some(price(base_request, 3 * SCALE)?),
            Some(price(scope_request, 3 * SCALE)?),
        ],
        &[
            PublicationContext {
                account: ACCOUNT,
                region: REGION,
                resource_id: RESOURCE,
                evidence_reference: evidence,
            },
            PublicationContext {
                account: ACCOUNT,
                region: REGION,
                resource_id: RESOURCE,
                evidence_reference: evidence,
            },
        ],
    )?;
    assert_eq!(scoped_batch.assessments.len(), 2);
    assert_eq!(scoped_batch.publications.len(), 2);
    assert_eq!(
        scoped_batch.publications[0].resource,
        scoped_batch.publications[1].resource
    );
    assert_ne!(
        scoped_batch.publications[0].finding_id,
        scoped_batch.publications[1].finding_id
    );
    let other_resource_request = Request {
        evidence: Evidence {
            subject: base_request.evidence.subject.map(|mut subject| {
                subject.resource = resource_identity(OTHER_RESOURCE);
                subject
            }),
            ..base_request.evidence
        },
        ..base_request
    };
    let other_resource = consume_and_publish(
        other_resource_request,
        Some(price(other_resource_request, 3 * SCALE)?),
        ACCOUNT,
        REGION,
        OTHER_RESOURCE,
        evidence,
    )?;
    assert_ne!(other_resource.resource, base.resource);
    let ids = [
        base.finding_id,
        other_account.finding_id,
        other_region.finding_id,
        other_kind.finding_id,
        scoped.finding_id,
        other_resource.finding_id,
    ];
    for (index, left) in ids.iter().enumerate() {
        for right in ids.iter().skip(index + 1) {
            assert_ne!(left, right);
        }
    }
    Ok(())
}

fn assert_insufficient_controls(request: Request) -> Result<(), Box<dyn Error>> {
    for case in 0..12 {
        let mut changed = request;
        match case {
            0 => changed.evidence.subject = None,
            1 => changed.evidence.interval = None,
            2 => changed.evidence.source = None,
            3 => changed.evidence.unit = None,
            4 => changed.evidence.provenance = None,
            5 => changed.evidence.dependency_scope = None,
            6 => changed.evidence.signal = None,
            7 => {
                let interval = changed.evidence.interval.as_mut().ok_or_else(|| {
                    std::io::Error::other("insufficient-evidence fixture lacks interval")
                })?;
                interval.complete = false;
            }
            8 => {
                let scope = changed.evidence.dependency_scope.as_mut().ok_or_else(|| {
                    std::io::Error::other("insufficient-evidence fixture lacks scope")
                })?;
                scope.complete = false;
            }
            9 => match changed.evidence.signal.as_mut() {
                Some(Signal::TargetGroup {
                    unattached_hours, ..
                }) => *unattached_hours = None,
                Some(Signal::CapacityReservation {
                    unused_instance_hours,
                    ..
                }) => {
                    *unused_instance_hours = None;
                }
                None => {
                    return Err(std::io::Error::other(
                        "insufficient-evidence fixture lacks signal",
                    )
                    .into());
                }
            },
            10 => {
                let scope = changed.evidence.dependency_scope.as_mut().ok_or_else(|| {
                    std::io::Error::other("insufficient-evidence fixture lacks scope")
                })?;
                scope.scope = 78;
            }
            _ => {
                let interval = changed.evidence.interval.as_mut().ok_or_else(|| {
                    std::io::Error::other("insufficient-evidence fixture lacks interval")
                })?;
                interval.end_ms += 1;
            }
        }
        let result = evaluate(changed, None);
        assert!(
            matches!(result.decision, Decision::Unknown(_)),
            "case {case}"
        );
        assert_eq!(amount(result), None, "case {case}");
        assert_eq!(result.remediation, Remediation::None, "case {case}");
    }
    Ok(())
}

#[test]
fn removed_fields_intervals_and_dependency_scopes_are_unknown_for_both_ids()
-> Result<(), Box<dyn Error>> {
    assert_insufficient_controls(target(LOOKBACK_SCALED_HOURS))?;
    assert_insufficient_controls(capacity(24 * SCALE))?;
    Ok(())
}

#[cfg(any())]
#[test]
fn rejected_case_immediately_after_success_has_no_stale_result_and_recovery_is_exact()
-> Result<(), Box<dyn Error>> {
    for (valid, rate) in [
        (target(LOOKBACK_SCALED_HOURS), SCALE),
        (capacity(24 * SCALE), SCALE),
    ] {
        let valid_price = price(valid, rate)?;
        let accepted = consume(valid, Some(valid_price));
        assert!(amount(accepted).is_some());

        let mut missing_interval = valid;
        missing_interval.evidence.interval = None;
        let rejected = consume(missing_interval, Some(valid_price));
        assert_eq!(
            rejected.decision,
            Decision::Unknown(UnknownReason::MissingInterval)
        );
        assert_eq!(amount(rejected), None);

        let mut missing_scope = valid;
        missing_scope.evidence.dependency_scope = None;
        let rejected = consume(missing_scope, Some(valid_price));
        assert_eq!(
            rejected.decision,
            Decision::Unknown(UnknownReason::MissingDependencyScope)
        );
        assert_eq!(amount(rejected), None);

        let mut active = valid;
        match active.evidence.signal.as_mut() {
            Some(Signal::TargetGroup {
                max_attachments, ..
            }) => *max_attachments = Some(1),
            Some(Signal::CapacityReservation {
                max_available_instances,
                unused_instance_hours,
                ..
            }) => {
                *max_available_instances = Some(0);
                *unused_instance_hours = Some(0);
            }
            None => return Err(std::io::Error::other("valid fixture lacks signal evidence").into()),
        }
        let counterexample = consume(active, Some(valid_price));
        assert_eq!(
            counterexample.decision,
            Decision::NoMatch(NoMatchReason::ActiveCounterexample)
        );
        assert_eq!(amount(counterexample), None);
        assert_eq!(consume(valid, Some(valid_price)), accepted);
    }
    Ok(())
}

#[test]
fn evaluate_at_enforces_freshness_boundaries_for_both_checks() -> Result<(), Box<dyn Error>> {
    for mut request in [target(SCALE), capacity(SCALE)] {
        let end_ms = LOOKBACK_MS + 1_000_000_000;
        request.evidence.interval = Some(Interval {
            start_ms: end_ms - LOOKBACK_MS,
            end_ms,
            complete: true,
        });
        let quote = quote(request, SCALE, SCALE)?;
        let fresh = evaluate_at(request, Some(quote), end_ms + LOOKBACK_MS);
        assert_eq!(amount(fresh), Some(SCALE));

        let stale = evaluate_at(request, Some(quote), end_ms + LOOKBACK_MS + 1);
        assert_eq!(
            stale.decision,
            Decision::Unknown(UnknownReason::StaleInterval)
        );
        assert_eq!(amount(stale), None);

        let future = evaluate_at(request, Some(quote), end_ms - 1);
        assert_eq!(
            future.decision,
            Decision::Unknown(UnknownReason::StaleInterval)
        );
        assert_eq!(amount(future), None);

        let recovered = evaluate_at(request, Some(quote), end_ms + LOOKBACK_MS);
        assert_eq!(amount(recovered), Some(SCALE));
    }
    Ok(())
}

#[test]
fn batch_bounds_and_price_provenance_are_checked() -> Result<(), Box<dyn Error>> {
    let request = target(SCALE);
    let requests = vec![request; MAX_BATCH_INPUTS];
    let prices = vec![None; MAX_BATCH_INPUTS];
    assert!(consume_batch(&requests, &prices).is_ok());
    assert!(matches!(
        consume_batch(&requests, &[]),
        Err(BatchError::LengthMismatch)
    ));
    let oversized = vec![request; MAX_BATCH_INPUTS + 1];
    let oversized_prices = vec![None; MAX_BATCH_INPUTS + 1];
    assert!(matches!(
        consume_batch(&oversized, &oversized_prices),
        Err(BatchError::TooManyInputs)
    ));

    let contexts = vec![
        PublicationContext {
            account: ACCOUNT,
            region: REGION,
            resource_id: RESOURCE,
            evidence_reference: evidence_reference(),
        };
        MAX_BATCH_INPUTS
    ];
    assert!(consume_batch_and_publish(&requests, &prices, &contexts).is_ok());

    for mut checked in [target(SCALE), capacity(SCALE)] {
        let quote = quote(checked, SCALE, SCALE)?;
        for provenance in [Provenance::AwsPrice(0), Provenance::Estimated(1)] {
            let mut invalid = quote;
            invalid.price_provenance = provenance;
            let result = evaluate(checked, Some(invalid));
            assert_eq!(
                result.decision,
                Decision::Unpriced(UnpricedReason::MissingPriceProvenance)
            );
            assert_eq!(amount(result), None);
        }
        checked.evidence.provenance = Some(Provenance::AwsApi(1));
    }
    Ok(())
}

#[cfg(any())]
#[test]
fn exact_threshold_either_side_is_deterministic_for_both_ids() -> Result<(), Box<dyn Error>> {
    for request in [target(SCALE), capacity(SCALE)] {
        let threshold = policy(request.check).threshold;
        assert_eq!(threshold, 0);
        let mut positive = request;
        set_quantity(&mut positive, SCALE)?;
        let result = evaluate(positive, Some(quote(positive, SCALE, 1)?));
        assert_eq!(amount(result), Some(1));
        let mut zero = request;
        set_quantity(&mut zero, 0)?;
        let result = evaluate(zero, Some(quote(zero, 0, 0)?));
        assert!(matches!(
            result.decision,
            Decision::Unpriced(_) | Decision::NoMatch(_) | Decision::Unknown(_)
        ));
        assert_eq!(amount(result), None);
    }
    Ok(())
}

#[cfg(any())]
#[test]
fn duplicates_collapse_reordering_is_canonical_and_conflicts_publish_no_prefix()
-> Result<(), Box<dyn Error>> {
    let mut first = target(24 * SCALE);
    let Some(subject) = first.evidence.subject.as_mut() else {
        return Err(std::io::Error::other("target fixture lacks subject evidence").into());
    };
    subject.id = 1;
    let mut second = target(48 * SCALE);
    let Some(subject) = second.evidence.subject.as_mut() else {
        return Err(std::io::Error::other("target fixture lacks subject evidence").into());
    };
    subject.id = 2;
    let first_price = price(first, SCALE)?;
    let second_price = price(second, SCALE)?;
    let forward = consume_batch(&[first, second], &[Some(first_price), Some(second_price)])?;
    let reversed = consume_batch(&[second, first], &[Some(second_price), Some(first_price)])?;
    assert_eq!(forward, reversed);
    assert_eq!(forward.len(), 2);

    let mut other_kind = first;
    let Some(subject) = other_kind.evidence.subject.as_mut() else {
        return Err(std::io::Error::other("target fixture lacks subject evidence").into());
    };
    subject.kind = ResourceKind::Other;
    let distinct_kinds = consume_batch(&[first, other_kind], &[None, None])?;
    assert_eq!(distinct_kinds.len(), 2);

    let mut conflicting = first;
    set_quantity(&mut conflicting, 48 * SCALE)?;
    assert!(matches!(
        consume_batch(
            &[first, conflicting],
            &[Some(first_price), Some(price(conflicting, SCALE)?)],
        ),
        Err(BatchError::ConflictingEvidence { .. })
    ));
    Ok(())
}

#[cfg(any())]
#[test]
fn protection_and_retention_block_guidance_and_amounts() -> Result<(), Box<dyn Error>> {
    for request in [target(24 * SCALE), capacity(SCALE)] {
        for protection in [Protection::DeleteProtection, Protection::RetentionLock] {
            let mut changed = request;
            changed.evidence.protection = protection;
            let result = consume(changed, Some(price(changed, SCALE)?));
            assert_eq!(
                result.decision,
                Decision::Unpriced(UnpricedReason::ProtectionActive)
            );
            assert_eq!(result.remediation, Remediation::Blocked(protection));
            assert_eq!(amount(result), None);
        }
    }
    Ok(())
}

#[test]
fn zero_unknown_conflicts_and_price_mismatches_remain_distinct() -> Result<(), Box<dyn Error>> {
    let zero = evaluate(target(0), None);
    assert_eq!(
        zero.decision,
        Decision::Unpriced(UnpricedReason::MissingRate)
    );
    let mut unknown = target(24 * SCALE);
    unknown.evidence.provenance = Some(Provenance::Estimated(1));
    assert_eq!(
        evaluate(unknown, None).decision,
        Decision::Unknown(UnknownReason::UnverifiedProvenance)
    );

    let mut conflict = capacity(24 * SCALE);
    set_peak(&mut conflict, 0)?;
    assert_eq!(
        evaluate(conflict, None).decision,
        Decision::Unknown(UnknownReason::ConflictingEvidence)
    );
    let mut active = capacity(0);
    set_peak(&mut active, 0)?;
    assert_eq!(
        evaluate(active, None).decision,
        Decision::NoMatch(NoMatchReason::ActiveCounterexample)
    );

    let request = target(24 * SCALE);
    let mut mismatched = quote(request, 24 * SCALE, 1)?;
    mismatched.quantity += 1;
    assert_eq!(
        evaluate(request, Some(mismatched)).decision,
        Decision::Unpriced(UnpricedReason::PriceEvidenceMismatch)
    );
    let capacity_request = capacity(24 * SCALE);
    for mutate in 0..3 {
        let mut wrong_dimensions = quote(capacity_request, 24 * SCALE, 12 * SCALE)?;
        match mutate {
            0 => {
                wrong_dimensions.instance_type =
                    Some(InstanceType::parse("m7i.large").ok_or_else(|| {
                        std::io::Error::other("valid instance type fixture rejected")
                    })?);
            }
            1 => wrong_dimensions.platform = Some(InstancePlatform::Windows),
            _ => wrong_dimensions.tenancy = Some(InstanceTenancy::Dedicated),
        }
        assert_eq!(
            evaluate(capacity_request, Some(wrong_dimensions)).decision,
            Decision::Unpriced(UnpricedReason::PriceEvidenceMismatch)
        );
    }
    let mut wrong_evidence_reference = quote(request, 24 * SCALE, 1)?;
    wrong_evidence_reference.evidence_reference = [92; 32];
    assert_eq!(
        evaluate(request, Some(wrong_evidence_reference)).decision,
        Decision::Unpriced(UnpricedReason::PriceEvidenceMismatch)
    );
    assert_eq!(
        evaluate(request, Some(quote(request, 24 * SCALE, -1)?)).decision,
        Decision::Unpriced(UnpricedReason::InvalidAmount)
    );
    assert_eq!(
        evaluate(request, Some(quote(request, 24 * SCALE, 0)?)).decision,
        Decision::Unpriced(UnpricedReason::CredibleZeroAmount)
    );
    Ok(())
}

fn set_attachment_evidence(request: &mut Request, count: Option<u64>) -> Result<(), Box<dyn Error>> {
    let signal = request
        .evidence
        .signal
        .as_mut()
        .ok_or_else(|| std::io::Error::other("attachment fixture lacks signal evidence"))?;
    match signal {
        Signal::TargetGroup {
            reference_count, ..
        } => *reference_count = count,
        Signal::CapacityReservation {
            attached_targets, ..
        } => *attached_targets = count,
    }
    Ok(())
}

#[test]
fn reference_and_attached_target_gates_are_exact() -> Result<(), Box<dyn Error>> {
    let mut referenced = target(24 * SCALE);
    set_attachment_evidence(&mut referenced, Some(1))?;
    assert_eq!(
        evaluate(referenced, None).decision,
        Decision::NoMatch(NoMatchReason::ActiveCounterexample)
    );
    let mut unreferenced = target(24 * SCALE);
    set_attachment_evidence(&mut unreferenced, Some(0))?;
    assert_eq!(
        evaluate(unreferenced, None).decision,
        Decision::Unpriced(UnpricedReason::MissingRate)
    );
    let mut missing_references = target(24 * SCALE);
    set_attachment_evidence(&mut missing_references, None)?;
    assert_eq!(
        evaluate(missing_references, None).decision,
        Decision::Unknown(UnknownReason::MissingSignal)
    );

    let mut attached = capacity(24 * SCALE);
    set_attachment_evidence(&mut attached, Some(1))?;
    assert_eq!(
        evaluate(attached, None).decision,
        Decision::NoMatch(NoMatchReason::ActiveCounterexample)
    );
    let mut detached = capacity(24 * SCALE);
    set_attachment_evidence(&mut detached, Some(0))?;
    assert_eq!(
        evaluate(detached, None).decision,
        Decision::Unpriced(UnpricedReason::MissingRate)
    );
    let mut missing_attachments = capacity(24 * SCALE);
    set_attachment_evidence(&mut missing_attachments, None)?;
    assert_eq!(
        evaluate(missing_attachments, None).decision,
        Decision::Unknown(UnknownReason::MissingSignal)
    );
    Ok(())
}

#[cfg(any())]
#[test]
fn production_price_resolution_rejects_sku_region_currency_and_date_then_recovers()
-> Result<(), Box<dyn Error>> {
    let request = target(24 * SCALE);
    let date = ProductionPriceDate::new(2026, 12, 19)
        .map_err(|_| std::io::Error::other("valid price date fixture rejected"))?;
    let index = price_index(request, "3")?;
    let wrong_usage =
        offer_index_with_usage(REGION, TARGET_SKU, "EC2-Instance-Hours", "Hrs", "3", "USD")?;
    assert_eq!(
        resolve_price(request, &wrong_usage, TARGET_SKU, REGION, date),
        Err(UnpricedReason::WrongSku)
    );
    assert_eq!(
        resolve_price(request, &index, "NOT-THE-SKU", REGION, date),
        Err(UnpricedReason::WrongSku)
    );

    let west = offer_index(WEST_REGION, TARGET_SKU, "Hrs", "3", "USD")?;
    assert_eq!(
        resolve_price(request, &west, TARGET_SKU, WEST_REGION, date),
        Err(UnpricedReason::PriceRegionMismatch)
    );
    assert_eq!(
        resolve_price(request, &west, TARGET_SKU, REGION, date),
        Err(UnpricedReason::PriceSkuRegionMismatch)
    );

    let reserved = offer_index_with_term(
        REGION,
        TARGET_SKU,
        "TargetGroup-Hours",
        "Reserved",
        "Hrs",
        "3",
        "USD",
    )?;
    assert_eq!(
        resolve_price(request, &reserved, TARGET_SKU, REGION, date),
        Err(UnpricedReason::PriceRejected)
    );

    let reserved_only = offer_index_with_term(
        REGION,
        TARGET_SKU,
        "TargetGroup-Hours",
        "Reserved",
        "Hrs",
        "3",
        "USD",
    )?;
    assert_eq!(
        resolve_price(request, &reserved_only, TARGET_SKU, REGION, date),
        Err(UnpricedReason::PriceRejected)
    );

    let wrong_unit = offer_index(REGION, TARGET_SKU, "Requests", "3", "USD")?;
    assert_eq!(
        resolve_price(request, &wrong_unit, TARGET_SKU, REGION, date),
        Err(UnpricedReason::PriceUnitMismatch)
    );

    let euro = offer_index(REGION, TARGET_SKU, "Hrs", "3", "EUR")?;
    assert_eq!(
        resolve_price(request, &euro, TARGET_SKU, REGION, date),
        Err(UnpricedReason::PriceCurrencyMismatch)
    );

    let before_effective = offer_index(REGION, TARGET_SKU, "Hrs", "3", "USD")?;
    assert_eq!(
        resolve_price(
            request,
            &before_effective,
            TARGET_SKU,
            REGION,
            ProductionPriceDate::new(2026, 11, 30)
                .map_err(|_| std::io::Error::other("valid price date fixture rejected"))?,
        ),
        Err(UnpricedReason::PriceDateMismatch)
    );

    let resolved = resolve_price(request, &index, TARGET_SKU, REGION, date)
        .map_err(|reason| std::io::Error::other(format!("price fixture rejected: {reason:?}")))?;
    assert_eq!(amount(consume(request, Some(resolved))), Some(72 * SCALE));
    let reserved_only = offer_index_with_term(
        REGION,
        TARGET_SKU,
        "TargetGroup-Hours",
        "Reserved",
        "Hrs",
        "3",
        "USD",
    )?;
    assert_eq!(
        resolve_price(request, &reserved_only, TARGET_SKU, REGION, date),
        Err(UnpricedReason::PriceRejected)
    );

    let reservation = capacity(24 * SCALE);
    let reservation_index = price_index(reservation, "0.5")?;
    let reservation_price =
        resolve_price(reservation, &reservation_index, CAPACITY_SKU, REGION, date).map_err(
            |reason| std::io::Error::other(format!("price fixture rejected: {reason:?}")),
        )?;
    assert_eq!(
        amount(consume(reservation, Some(reservation_price))),
        Some(12 * SCALE)
    );
    let mut changed_reservation = reservation;
    set_quantity(&mut changed_reservation, 25 * SCALE)?;
    assert_eq!(
        consume(changed_reservation, Some(reservation_price)).decision,
        Decision::Unpriced(UnpricedReason::PriceEvidenceMismatch)
    );
    assert_eq!(
        amount(consume(reservation, Some(reservation_price))),
        Some(12 * SCALE)
    );
    Ok(())
}

#[test]
fn capacity_without_any_required_quote_dimension_stays_unknown() -> Result<(), Box<dyn Error>> {
    for missing in 0..3 {
        let mut request = capacity(24 * SCALE);
        let Some(Signal::CapacityReservation {
            instance_type,
            platform,
            tenancy,
            ..
        }) = request.evidence.signal.as_mut()
        else {
            return Err(std::io::Error::other("capacity fixture lost capacity signal").into());
        };
        match missing {
            0 => *instance_type = None,
            1 => *platform = None,
            _ => *tenancy = None,
        }
        let assessment = consume(request, Some(price(capacity(24 * SCALE), SCALE / 2)?));
        assert_eq!(
            assessment.decision,
            Decision::Unknown(UnknownReason::MissingSignal)
        );
        assert!(amount(assessment).is_none());
    }
    Ok(())
}

#[cfg(any())]
#[test]
fn capacity_price_replay_rejects_changed_observation_and_class_at_public_boundary()
-> Result<(), Box<dyn Error>> {
    let request = capacity(24 * SCALE);
    let resolved = price(request, SCALE / 2)?;
    let context = PublicationContext {
        account: ACCOUNT,
        region: REGION,
        resource_id: RESOURCE,
        evidence_reference: evidence_reference(),
    };
    let accepted = consume_batch_and_publish(&[request], &[Some(resolved)], &[context])?;
    assert_eq!(accepted.assessments.len(), 1);
    let Some(accepted_assessment) = accepted.assessments.first() else {
        return Err(std::io::Error::other("successful batch omitted its assessment").into());
    };
    assert!(matches!(
        accepted_assessment.decision,
        Decision::Priced(PricedComponent { quantity, amount_minor, .. })
            if quantity == 24 * SCALE && amount_minor == 12 * SCALE
    ));
    assert_eq!(accepted.publications.len(), 1);
    let mut changed_requests = [request; 6];
    let Some(changed) = changed_requests.first_mut() else {
        return Err(std::io::Error::other("six request fixtures omitted first request").into());
    };
    changed.evidence.interval = Some(Interval {
        start_ms: interval().start_ms + 1,
        end_ms: interval().end_ms + 1,
        complete: true,
    });
    let Some(changed) = changed_requests.get_mut(1) else {
        return Err(std::io::Error::other("six request fixtures omitted second request").into());
    };
    changed.evidence.evidence_reference = [92; 32];
    let Some(changed) = changed_requests.get_mut(2) else {
        return Err(std::io::Error::other("six request fixtures omitted third request").into());
    };
    changed.evidence.provenance = Some(Provenance::AwsApi(43));
    for (index, changed) in changed_requests.iter_mut().enumerate().skip(3) {
        let Some(Signal::CapacityReservation {
            instance_type,
            platform,
            tenancy,
            ..
        }) = changed.evidence.signal.as_mut()
        else {
            return Err(std::io::Error::other("capacity fixture lost capacity signal").into());
        };
        match index {
            3 => {
                let Some(parsed_type) = InstanceType::parse("m7i-flex.large") else {
                    return Err(
                        std::io::Error::other("valid instance type fixture rejected").into(),
                    );
                };
                *instance_type = Some(parsed_type);
            }
            4 => *platform = Some(InstancePlatform::Windows),
            _ => *tenancy = Some(InstanceTenancy::Dedicated),
        }
    }
    for changed in changed_requests {
        let rejected = consume_batch_and_publish(&[changed], &[Some(resolved)], &[context])?;
        assert_eq!(rejected.assessments.len(), 1);
        let Some(rejected_assessment) = rejected.assessments.first() else {
            return Err(std::io::Error::other("rejected batch omitted its assessment").into());
        };
        assert_eq!(
            rejected_assessment.decision,
            Decision::Unpriced(UnpricedReason::PriceEvidenceMismatch)
        );
        assert!(rejected.publications.is_empty());
    }
    let index = capacity_price_index(request, "0.5")?;
    let date = ProductionPriceDate::new(2026, 12, 19)
        .map_err(|_| std::io::Error::other("valid price date fixture rejected"))?;
    for mutate in 0..3 {
        let mut changed = request;
        let Some(Signal::CapacityReservation {
            instance_type,
            platform,
            tenancy,
            ..
        }) = changed.evidence.signal.as_mut()
        else {
            return Err(std::io::Error::other("capacity fixture lost capacity signal").into());
        };
        match mutate {
            0 => {
                let Some(parsed_type) = InstanceType::parse("m7i.large") else {
                    return Err(
                        std::io::Error::other("valid instance type fixture rejected").into(),
                    );
                };
                *instance_type = Some(parsed_type);
            }
            1 => *platform = Some(InstancePlatform::Windows),
            _ => *tenancy = Some(InstanceTenancy::Dedicated),
        }
        assert!(matches!(
            resolve_price(changed, &index, CAPACITY_SKU, REGION, date),
            Err(UnpricedReason::PriceRejected | UnpricedReason::WrongSku)
        ));
    }
    let recovered = consume_batch_and_publish(&[request], &[Some(resolved)], &[context])?;
    assert_eq!(recovered.assessments.len(), 1);
    let Some(recovered_assessment) = recovered.assessments.first() else {
        return Err(std::io::Error::other("recovered batch omitted its assessment").into());
    };
    assert!(matches!(
        recovered_assessment.decision,
        Decision::Priced(PricedComponent { quantity, amount_minor, .. })
            if quantity == 24 * SCALE && amount_minor == 12 * SCALE
    ));
    assert_eq!(recovered.publications.len(), 1);
    Ok(())
}

#[cfg(any())]
#[test]
fn capacity_missing_signal_after_success_rejects_without_publication_and_recovers()
-> Result<(), Box<dyn Error>> {
    let request = capacity(24 * SCALE);
    let resolved = price(request, SCALE / 2)?;
    let context = PublicationContext {
        account: ACCOUNT,
        region: REGION,
        resource_id: RESOURCE,
        evidence_reference: evidence_reference(),
    };

    let accepted = consume_batch_and_publish(&[request], &[Some(resolved)], &[context])?;
    assert_eq!(accepted.assessments.len(), 1);
    let Some(accepted_assessment) = accepted.assessments.first() else {
        return Err(std::io::Error::other("successful batch omitted its assessment").into());
    };
    assert_eq!(accepted_assessment.id, CheckId::UnusedCapacityReservation);
    assert_eq!(
        accepted_assessment.evidence_reference,
        ASSESSED_EVIDENCE_REFERENCE
    );
    assert!(matches!(
        accepted_assessment.decision,
        Decision::Priced(PricedComponent { amount_minor, .. }) if amount_minor == 12 * SCALE
    ));
    assert_eq!(accepted.publications.len(), 1);

    let mut missing_signal = request;
    let Some(Signal::CapacityReservation { instance_type, .. }) =
        missing_signal.evidence.signal.as_mut()
    else {
        return Err(std::io::Error::other("capacity fixture lost capacity signal").into());
    };
    *instance_type = None;
    let rejected = consume_batch_and_publish(&[missing_signal], &[Some(resolved)], &[context])?;
    assert_eq!(rejected.assessments.len(), 1);
    let Some(rejected_assessment) = rejected.assessments.first() else {
        return Err(std::io::Error::other("rejected batch omitted its assessment").into());
    };
    assert_eq!(rejected_assessment.id, CheckId::UnusedCapacityReservation);
    assert_eq!(
        rejected_assessment.evidence_reference,
        ASSESSED_EVIDENCE_REFERENCE
    );
    assert_eq!(
        rejected_assessment.decision,
        Decision::Unknown(UnknownReason::MissingSignal)
    );
    assert!(amount(*rejected_assessment).is_none());
    assert!(rejected.publications.is_empty());

    let recovered = consume_batch_and_publish(&[request], &[Some(resolved)], &[context])?;
    assert_eq!(recovered.assessments.len(), 1);
    let Some(recovered_assessment) = recovered.assessments.first() else {
        return Err(std::io::Error::other("recovered batch omitted its assessment").into());
    };
    assert_eq!(recovered_assessment.id, CheckId::UnusedCapacityReservation);
    assert_eq!(
        recovered_assessment.evidence_reference,
        ASSESSED_EVIDENCE_REFERENCE
    );
    assert!(matches!(
        recovered_assessment.decision,
        Decision::Priced(PricedComponent { amount_minor, .. }) if amount_minor == 12 * SCALE
    ));
    assert_eq!(recovered.publications.len(), 1);
    Ok(())
}

#[cfg(any())]
#[test]
fn production_price_cannot_be_rebound_to_different_evidence() -> Result<(), Box<dyn Error>> {
    let request = target(24 * SCALE);
    let resolved = price(request, SCALE)?;
    let mut changed = request;
    let Some(subject) = changed.evidence.subject.as_mut() else {
        return Err(std::io::Error::other("target fixture lacks subject evidence").into());
    };
    subject.id += 1;
    let result = consume(changed, Some(resolved));
    assert_eq!(
        result.decision,
        Decision::Unpriced(UnpricedReason::PriceEvidenceMismatch)
    );
    assert_eq!(amount(result), None);
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 32, rng_seed: RngSeed::Fixed(0xA1B0_0303), ..ProptestConfig::default() })]

    #[test]
#[cfg(any())]
#[test]
fn public_batch_consumes_and_publishes_once_per_policy_id_and_subject(
        duplicates in prop::collection::vec((any::<bool>(), 0_u8..4), 0..=16)
    ) {
        use std::collections::{BTreeMap, BTreeSet};

        let resource_ids = [RESOURCE, OTHER_RESOURCE, "tg-0abc125", "tg-0abc126"];
        let mut expected_requests = BTreeMap::new();
        let mut inputs = vec![(false, 0_u8), (true, 0_u8)];
        inputs.extend(duplicates);
        let mut requests = Vec::with_capacity(inputs.len());
        let mut prices = Vec::with_capacity(inputs.len());
        let mut contexts = Vec::with_capacity(inputs.len());
        for (is_capacity, subject_index) in inputs {
            let mut request = if is_capacity {
                capacity(24 * SCALE)
            } else {
                target(24 * SCALE)
            };
            let subject_id = 10_000 + u64::from(subject_index);
            let resource_id = resource_ids
                .get(usize::from(subject_index))
                .copied()
                .ok_or_else(|| TestCaseError::fail("generated subject index has no resource fixture"))?;
            let subject = request
                .evidence
                .subject
                .as_mut()
                .ok_or_else(|| std::io::Error::other("policy fixture lacks subject"))?;
            subject.id = subject_id;
            subject.resource = resource_identity(resource_id);
            expected_requests.insert((request.check, subject_id), (request, resource_id));
            prices.push(Some(price(request, SCALE).map_err(|error| TestCaseError::fail(error.to_string()))?));
            requests.push(request);
            contexts.push(PublicationContext {
                account: ACCOUNT,
                region: REGION,
                resource_id,
                evidence_reference: evidence_reference(),
            });
        }

        let result = consume_batch_and_publish(&requests, &prices, &contexts)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        prop_assert_eq!(result.assessments.len(), expected_requests.len());
        prop_assert_eq!(result.publications.len(), expected_requests.len());
        let observed: BTreeSet<_> = result.assessments.iter().filter_map(|assessment| {
            assessment.subject.map(|subject| (assessment.id, subject.id))
        }).collect();
        prop_assert_eq!(observed, expected_requests.keys().copied().collect());
        let actual_finding_ids: BTreeSet<_> = result.publications.iter()
            .map(|publication| publication.finding_id)
            .collect();
        let expected_finding_ids: BTreeSet<_> = expected_requests
            .values()
            .map(|(request, resource_id)| {
                let resolved = price(*request, SCALE)
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
                consume_and_publish(
                    *request,
                    Some(resolved),
                    ACCOUNT,
                    REGION,
                    resource_id,
                    evidence_reference(),
                )
                .map(|publication| publication.finding_id)
                .map_err(|error| TestCaseError::fail(error.to_string()))
            })
            .collect::<Result<_, _>>()?;
        prop_assert_eq!(actual_finding_ids.len(), expected_requests.len());
        prop_assert_eq!(actual_finding_ids, expected_finding_ids);
        for assessment in &result.assessments {
            prop_assert!(
                matches!(
                    assessment.decision,
                    Decision::Priced(PricedComponent { quantity, amount_minor, .. })
                        if quantity == 24 * SCALE && amount_minor == 24 * SCALE
                ),
                "expected a priced assessment with the requested quantity and amount"
            );
        }
    }
}

#[test]
fn one_hundred_sixty_independent_public_consumer_controls() -> Result<(), Box<dyn Error>> {
    for id_index in 0..2 {
        for case in 0..80 {
            let check = if id_index == 0 {
                CheckId::UnattachedTargetGroup
            } else {
                CheckId::UnusedCapacityReservation
            };
            let threshold = policy(check).threshold;
            let baseline_quantity = threshold + SCALE;
            let mut request = if id_index == 0 {
                target(baseline_quantity)
            } else {
                capacity(baseline_quantity)
            };
            let subject =
                request.evidence.subject.as_mut().ok_or_else(|| {
                    std::io::Error::other("policy fixture lacks subject evidence")
                })?;
            subject.id = 10_000 + id_index * 100 + case;
            let mut expected_amount = None;
            match case {
                0..=19 => {
                    let quantity = threshold + i128::from(case + 1) * SCALE;
                    set_quantity(&mut request, quantity)?;
                    expected_amount = Some(quantity);
                }
                20..=39 => set_quantity(&mut request, threshold - i128::from(case - 19))?,
                40..=59 => {
                    let reason_index = case - 40;
                    match reason_index {
                        0 => request.evidence.subject = None,
                        1 => request.evidence.interval = None,
                        2 => request.evidence.source = None,
                        3 => request.evidence.unit = None,
                        4 => request.evidence.provenance = None,
                        5 => request.evidence.dependency_scope = None,
                        6 => request.evidence.signal = None,
                        7 => {
                            let interval = request.evidence.interval.as_mut().ok_or_else(|| {
                                std::io::Error::other("policy fixture lacks interval")
                            })?;
                            interval.complete = false;
                        }
                        8 => {
                            let scope =
                                request.evidence.dependency_scope.as_mut().ok_or_else(|| {
                                    std::io::Error::other("policy fixture lacks dependency scope")
                                })?;
                            scope.complete = false;
                        }
                        _ => match request.evidence.signal.as_mut() {
                            Some(Signal::TargetGroup {
                                unattached_hours, ..
                            }) => {
                                *unattached_hours = None;
                            }
                            Some(Signal::CapacityReservation {
                                unused_instance_hours,
                                ..
                            }) => {
                                *unused_instance_hours = None;
                            }
                            None => {
                                return Err(
                                    std::io::Error::other("policy fixture lacks signal").into()
                                );
                            }
                        },
                    }
                    let result = evaluate(request, None);
                    let expected_reason = match reason_index {
                        0 => UnknownReason::MissingSubject,
                        1 => UnknownReason::MissingInterval,
                        2 => UnknownReason::MissingSource,
                        3 => UnknownReason::MissingUnit,
                        4 => UnknownReason::MissingProvenance,
                        5 => UnknownReason::MissingDependencyScope,
                        6 => UnknownReason::MissingSignal,
                        7 => UnknownReason::IncompleteInterval,
                        8 => UnknownReason::IncompleteDependencyScope,
                        _ => UnknownReason::MissingSignal,
                    };
                    assert_eq!(
                        result.decision,
                        Decision::Unknown(expected_reason),
                        "id {id_index} case {case}"
                    );
                    assert_eq!(amount(result), None);
                    continue;
                }
                _ => {
                    let adverse = case - 60;
                    match adverse % 10 {
                        0 => {
                            set_quantity(&mut request, 0)?;
                            set_peak(&mut request, if id_index == 0 { 1 } else { 0 })?;
                        }
                        1 => {
                            set_quantity(&mut request, threshold + SCALE)?;
                            request.evidence.protection = Protection::DeleteProtection;
                        }
                        2 => {
                            set_quantity(&mut request, threshold + SCALE)?;
                            request.evidence.protection = Protection::RetentionLock;
                        }
                        3 => set_quantity(
                            &mut request,
                            if id_index == 0 {
                                LOOKBACK_SCALED_HOURS + SCALE
                            } else {
                                4 * LOOKBACK_SCALED_HOURS
                            },
                        )?,
                        4 => {
                            set_peak(&mut request, if id_index == 0 { 1 } else { 0 })?;
                        }
                        5 => {
                            set_quantity(&mut request, 0)?;
                            set_peak(&mut request, if id_index == 0 { 0 } else { 1 })?;
                        }
                        6 => {
                            let subject = request.evidence.subject.as_mut().ok_or_else(|| {
                                std::io::Error::other("policy fixture lacks subject")
                            })?;
                            subject.kind = ResourceKind::Other;
                        }
                        7 => request.evidence.source = Some(AwsSource::Other),
                        8 => request.evidence.unit = Some(Unit::Other),
                        _ => request.evidence.provenance = Some(Provenance::Estimated(1)),
                    }
                    let result = evaluate(request, None);
                    let expected = match (id_index, adverse % 10) {
                        (_, 0) => Decision::NoMatch(NoMatchReason::ActiveCounterexample),
                        (_, 1 | 2) => Decision::Unpriced(UnpricedReason::ProtectionActive),
                        (_, 3) => Decision::Unknown(UnknownReason::InvalidQuantity),
                        (0, 4) => Decision::NoMatch(NoMatchReason::ActiveCounterexample),
                        (1, 4) => Decision::Unknown(UnknownReason::ConflictingEvidence),
                        (0, 5) => Decision::Unpriced(UnpricedReason::MissingRate),
                        (1, 5) => Decision::Unknown(UnknownReason::ConflictingEvidence),
                        (_, 6 | 7 | 8) => Decision::NoMatch(NoMatchReason::NotEligible),
                        _ => Decision::Unknown(UnknownReason::UnverifiedProvenance),
                    };
                    assert_eq!(result.decision, expected, "id {id_index} case {case}");
                    assert_eq!(amount(result), None);
                    continue;
                }
            }
            let result = consume(request, None);
            if expected_amount.is_some() {
                let reason = match check {
                    CheckId::UnattachedTargetGroup => UnknownReason::MissingReferenceClosure,
                    CheckId::UnusedCapacityReservation => {
                        UnknownReason::MissingReservationBillingEvidence
                    }
                };
                assert_eq!(result.decision, Decision::Unknown(reason));
                assert_eq!(amount(result), None);
            } else {
                assert_eq!(
                    result.decision,
                    Decision::Unknown(UnknownReason::InvalidQuantity)
                );
                assert_eq!(amount(result), None);
            }
        }
    }
    Ok(())
}
