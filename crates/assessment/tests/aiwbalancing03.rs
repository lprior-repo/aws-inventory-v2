use std::error::Error;
use std::time::{SystemTime, UNIX_EPOCH};

use inventory_assessment::{
    evidence::fact::EvidenceReference,
    prices::{
        p01::PriceDate as ProductionPriceDate,
        p02::{PriceIndex, ingest_offer_file},
        p04::EC2_FAMILY,
    },
    waste::wbalancing03::{
        Assessment, AwsSource, CheckId, Decision, DependencyScope, Evidence, InstancePlatform,
        InstanceTenancy, InstanceType, Interval, LOOKBACK_MS, LOOKBACK_SCALED_HOURS, NoMatchReason,
        ProductionPrice, Protection, Provenance, PublicationContext, PublicationError, Remediation,
        Request, ResourceKind, SCALE, SavingsPublication, Signal, Subject, Unit, UnknownReason,
        UnpricedReason, account_identity, consume, consume_and_publish, consume_batch,
        consume_batch_and_publish, policy, region_id, resolve_price, resource_identity,
    },
};
use inventory_core::inventory::Region;
use inventory_fleet_core::Partition;

const ACCOUNT: &str = "123456789012";
const REGION: &str = "us-east-1";
const RESOURCE: &str = "tg-0abc123";
const TARGET_ID: u64 = 101;
const CAPACITY_ID: u64 = 201;
const TARGET_SKU: &str = "TG-HOURLY";
const CAPACITY_SKU: &str = "CR-HOURLY";
const EVIDENCE_BYTES: [u8; 32] = [73; 32];

fn evidence_reference() -> EvidenceReference {
    EvidenceReference::from_bytes(EVIDENCE_BYTES)
}

fn context() -> PublicationContext<'static> {
    PublicationContext {
        account: ACCOUNT,
        region: REGION,
        resource_id: RESOURCE,
        evidence_reference: evidence_reference(),
    }
}

fn interval() -> Interval {
    let end_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|elapsed| u64::try_from(elapsed.as_millis()).ok())
        .unwrap_or(LOOKBACK_MS);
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

fn target_with(id: u64, hours: i128) -> Request {
    Request {
        check: CheckId::UnattachedTargetGroup,
        evidence: Evidence {
            subject: Some(subject(ResourceKind::TargetGroup, id)),
            interval: Some(interval()),
            source: Some(AwsSource::Elbv2DescribeTargetGroups),
            unit: Some(Unit::TargetGroupHours),
            provenance: Some(Provenance::AwsApi(41)),
            evidence_reference: EVIDENCE_BYTES,
            dependency_scope: Some(DependencyScope {
                scope: 77,
                complete: true,
            }),
            signal: Some(Signal::TargetGroup {
                max_attachments: Some(0),
                unattached_hours: Some(hours),
            }),
            protection: Protection::None,
        },
    }
}

fn target(hours: i128) -> Request {
    target_with(TARGET_ID, hours)
}

fn capacity_with(
    id: u64,
    hours: i128,
    total: u16,
    available: u16,
) -> Result<Request, Box<dyn Error>> {
    let instance_type = InstanceType::parse("m5.large")
        .ok_or_else(|| std::io::Error::other("invalid integration instance type"))?;
    Ok(Request {
        check: CheckId::UnusedCapacityReservation,
        evidence: Evidence {
            subject: Some(subject(ResourceKind::CapacityReservation, id)),
            interval: Some(interval()),
            source: Some(AwsSource::Ec2DescribeCapacityReservations),
            unit: Some(Unit::InstanceHours),
            provenance: Some(Provenance::AwsApi(42)),
            evidence_reference: EVIDENCE_BYTES,
            dependency_scope: Some(DependencyScope {
                scope: 77,
                complete: true,
            }),
            signal: Some(Signal::CapacityReservation {
                total_instances: Some(total),
                max_available_instances: Some(available),
                unused_instance_hours: Some(hours),
                instance_type: Some(instance_type),
                platform: Some(InstancePlatform::Linux),
                tenancy: Some(InstanceTenancy::Shared),
            }),
            protection: Protection::None,
        },
    })
}

fn capacity(hours: i128, total: u16, available: u16) -> Result<Request, Box<dyn Error>> {
    capacity_with(CAPACITY_ID, hours, total, available)
}

fn sku(check: CheckId) -> &'static str {
    match check {
        CheckId::UnattachedTargetGroup => TARGET_SKU,
        CheckId::UnusedCapacityReservation => CAPACITY_SKU,
    }
}

fn price_index(check: CheckId, amount: &str) -> Result<PriceIndex, Box<dyn Error>> {
    let sku = sku(check);
    let product = match check {
        CheckId::UnattachedTargetGroup => serde_json::json!({
            "sku": sku,
            "attributes": {
                "regionCode": REGION,
                "servicecode": "AWSELB",
                "usagetype": "TargetGroup-Hours"
            }
        }),
        CheckId::UnusedCapacityReservation => serde_json::json!({
            "sku": sku,
            "productFamily": EC2_FAMILY,
            "attributes": {
                "instanceType": "m5.large",
                "operatingSystem": "Linux",
                "platform": "NA",
                "regionCode": REGION,
                "tenancy": "Shared",
                "licenseModel": "No License required",
                "servicecode": "AmazonEC2"
            }
        }),
    };
    let term = serde_json::json!({
        "sku": sku,
        "offerTermCode": "OnDemand-term",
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
        "products": {(sku): product},
        "terms": {"OnDemand": {(sku): {(format!("{sku}.OnDemand")): term}}}
    });
    let bytes = serde_json::to_vec(&document)?;
    let region = Region::parse(REGION)
        .ok_or_else(|| std::io::Error::other("invalid integration price region"))?;
    Ok(ingest_offer_file(Partition::Aws, region, &bytes)?)
}

fn production_price(request: Request, amount: &str) -> Result<ProductionPrice, Box<dyn Error>> {
    let index = price_index(request.check, amount)?;
    let date = ProductionPriceDate::new(2026, 12, 19)?;
    let price =
        resolve_price(request, &index, sku(request.check), REGION, date).map_err(|reason| {
            std::io::Error::other(format!("integration price rejected: {reason:?}"))
        })?;
    Ok(price)
}

fn row_for<'a>(
    rows: &'a [Assessment],
    request: &Request,
) -> Result<&'a Assessment, Box<dyn Error>> {
    rows.iter()
        .find(|row| row.id == request.check && row.subject == request.evidence.subject)
        .ok_or_else(|| std::io::Error::other("public batch omitted request").into())
}

fn assert_no_savings(assessment: &Assessment) {
    assert!(!matches!(assessment.decision, Decision::Priced(_)));
}

fn assert_priced(
    assessment: Assessment,
    request: Request,
    expected_quantity: i128,
    expected_amount: i128,
) -> Result<(), Box<dyn Error>> {
    assert_eq!(assessment.id, request.check);
    assert_eq!(assessment.subject, request.evidence.subject);
    assert_eq!(assessment.interval, request.evidence.interval);
    assert_eq!(assessment.source, request.evidence.source);
    assert_eq!(assessment.unit, request.evidence.unit);
    assert_eq!(assessment.provenance, request.evidence.provenance);
    assert_eq!(
        assessment.evidence_reference,
        request.evidence.evidence_reference
    );

    let decision = assessment.decision;
    let Decision::Priced(component) = decision else {
        return Err(
            std::io::Error::other(format!("expected priced assessment, got {decision:?}")).into(),
        );
    };
    assert_eq!(component.quantity, expected_quantity);
    assert_eq!(component.amount_minor, expected_amount);
    assert_eq!(component.currency, *b"USD");
    assert!(matches!(
        component.price_provenance,
        Provenance::AwsPrice(observation) if observation > 0
    ));
    assert_eq!(component.rate_date.year, 2026);
    assert_eq!(component.rate_date.month, 12);
    assert_eq!(component.rate_date.day, 19);
    Ok(())
}

fn assert_publication(
    publication: &SavingsPublication,
    expected_usd_micros: u64,
    context: PublicationContext<'_>,
    request: Request,
) {
    assert_eq!(publication.usd_micros, expected_usd_micros);
    assert_eq!(publication.resource.account.as_str(), context.account);
    assert_eq!(publication.resource.region.as_str(), context.region);
    let subject = request
        .evidence
        .subject
        .expect("priced request has a subject");
    let kind = match subject.kind {
        ResourceKind::TargetGroup => "AWS::ElasticLoadBalancingV2::TargetGroup",
        ResourceKind::CapacityReservation => "AWS::EC2::CapacityReservation",
        ResourceKind::Other => unreachable!(),
    };
    assert_eq!(publication.resource.kind.as_str(), kind);
    assert_eq!(publication.resource.id.as_str(), context.resource_id);
    assert!(publication.csv.contains(",USD,weekly,known\r\n"));
}

fn assert_success_case(
    request: Request,
    price: ProductionPrice,
    context: PublicationContext<'_>,
    expected_quantity: i128,
    expected_amount: i128,
    expected_usd_micros: u64,
) -> Result<(), Box<dyn Error>> {
    let assessed = consume(request, Some(price));
    assert_priced(assessed, request, expected_quantity, expected_amount)?;
    let published = consume_and_publish(
        request,
        Some(price),
        context.account,
        context.region,
        context.resource_id,
        context.evidence_reference,
    )?;
    assert_publication(&published, expected_usd_micros, context, request);
    let repeated = consume_and_publish(
        request,
        Some(price),
        context.account,
        context.region,
        context.resource_id,
        context.evidence_reference,
    )?;
    assert_eq!(published, repeated);

    let requests = [request, request];
    let prices = [Some(price), Some(price)];
    let contexts = [context, context];
    assert_eq!(consume_batch(&requests, &prices)?, vec![assessed]);
    let batch = consume_batch_and_publish(&requests, &prices, &contexts)?;
    assert_eq!(batch.assessments, vec![assessed]);
    assert_eq!(batch.publications, vec![published]);
    Ok(())
}

fn assert_protection(request: Request, price: ProductionPrice, protection: Protection) {
    let mut protected = request;
    protected.evidence.protection = protection;
    let assessment = consume(protected, Some(price));
    assert_eq!(
        assessment.decision,
        Decision::Unpriced(UnpricedReason::ProtectionActive)
    );
    assert_eq!(assessment.remediation, Remediation::Blocked(protection));
    assert_no_savings(&assessment);
    let context = context();
    assert!(matches!(
        consume_and_publish(
            protected,
            Some(price),
            context.account,
            context.region,
            context.resource_id,
            context.evidence_reference,
        ),
        Err(PublicationError::NotPriced)
    ));
}

#[test]
fn deployed_examples_price_exact_maxima_and_repeat_through_public_consumer()
-> Result<(), Box<dyn Error>> {
    let target_request = target(LOOKBACK_SCALED_HOURS);
    let target_price = production_price(target_request, "3")?;
    let capacity_request = capacity(LOOKBACK_SCALED_HOURS, 4, 1)?;
    let capacity_price = production_price(capacity_request, "0.5")?;

    assert_success_case(
        target_request,
        target_price,
        context(),
        LOOKBACK_SCALED_HOURS,
        3 * LOOKBACK_SCALED_HOURS,
        504_000_000,
    )?;
    assert_success_case(
        capacity_request,
        capacity_price,
        context(),
        LOOKBACK_SCALED_HOURS,
        LOOKBACK_SCALED_HOURS / 2,
        84_000_000,
    )?;

    let requests = [
        target_request,
        capacity_request,
        target_request,
        capacity_request,
    ];
    let prices = [
        Some(target_price),
        Some(capacity_price),
        Some(target_price),
        Some(capacity_price),
    ];
    let contexts = [context(), context(), context(), context()];
    let batch = consume_batch_and_publish(&requests, &prices, &contexts)?;
    assert_eq!(batch.assessments.len(), 2);
    assert!(
        batch
            .assessments
            .contains(&consume(target_request, Some(target_price)))
    );
    assert!(
        batch
            .assessments
            .contains(&consume(capacity_request, Some(capacity_price)))
    );
    assert_eq!(batch.publications.len(), 2);
    Ok(())
}

#[test]
fn missing_capacity_counts_are_unknown_and_never_publish() -> Result<(), Box<dyn Error>> {
    let request = capacity(LOOKBACK_SCALED_HOURS, 4, 1)?;
    let price = production_price(request, "0.5")?;
    let context = context();
    let mut missing_total = request;
    if let Some(Signal::CapacityReservation {
        total_instances, ..
    }) = missing_total.evidence.signal.as_mut()
    {
        *total_instances = None;
    }
    let mut missing_available = request;
    if let Some(Signal::CapacityReservation {
        max_available_instances,
        ..
    }) = missing_available.evidence.signal.as_mut()
    {
        *max_available_instances = None;
    }
    let mut missing_hours = request;
    if let Some(Signal::CapacityReservation {
        unused_instance_hours,
        ..
    }) = missing_hours.evidence.signal.as_mut()
    {
        *unused_instance_hours = None;
    }
    for missing in [missing_total, missing_available, missing_hours] {
        let assessment = consume(missing, Some(price));
        assert_eq!(
            assessment.decision,
            Decision::Unknown(UnknownReason::MissingSignal)
        );
        assert_no_savings(&assessment);
        assert!(matches!(
            consume_and_publish(
                missing,
                Some(price),
                context.account,
                context.region,
                context.resource_id,
                context.evidence_reference,
            ),
            Err(PublicationError::NotPriced)
        ));
        let batch = consume_batch_and_publish(&[missing], &[Some(price)], &[context])?;
        assert_eq!(batch.assessments, vec![assessment]);
        assert!(batch.publications.is_empty());
    }
    Ok(())
}

#[test]
fn adverse_rows_follow_valid_rows_and_recover_without_stale_publication()
-> Result<(), Box<dyn Error>> {
    let target_request = target(LOOKBACK_SCALED_HOURS);
    let target_price = production_price(target_request, "1")?;
    let capacity_request = capacity(LOOKBACK_SCALED_HOURS, 4, 1)?;
    let capacity_price = production_price(capacity_request, "1")?;

    let mut target_missing_source = target_with(102, LOOKBACK_SCALED_HOURS);
    target_missing_source.evidence.source = None;
    let mut target_missing_interval = target_with(103, LOOKBACK_SCALED_HOURS);
    target_missing_interval.evidence.interval = None;
    let mut target_missing_scope = target_with(104, LOOKBACK_SCALED_HOURS);
    target_missing_scope.evidence.dependency_scope = None;
    let mut target_active = target_with(105, LOOKBACK_SCALED_HOURS);
    target_active.evidence.signal = Some(Signal::TargetGroup {
        max_attachments: Some(1),
        unattached_hours: Some(LOOKBACK_SCALED_HOURS),
    });

    let mut capacity_missing_source = capacity_with(202, LOOKBACK_SCALED_HOURS, 4, 1)?;
    capacity_missing_source.evidence.source = None;
    let mut capacity_missing_interval = capacity_with(203, LOOKBACK_SCALED_HOURS, 4, 1)?;
    capacity_missing_interval.evidence.interval = None;
    let mut capacity_missing_scope = capacity_with(204, LOOKBACK_SCALED_HOURS, 4, 1)?;
    capacity_missing_scope.evidence.dependency_scope = None;
    let capacity_active = capacity_with(205, 0, 4, 0)?;
    let capacity_conflict = capacity_with(206, SCALE, 1, 0)?;
    let mut target_missing_signal = target_request;
    target_missing_signal.evidence.signal = Some(Signal::TargetGroup {
        max_attachments: Some(0),
        unattached_hours: None,
    });
    let mut capacity_missing_signal = capacity_request;
    if let Some(Signal::CapacityReservation {
        unused_instance_hours,
        ..
    }) = capacity_missing_signal.evidence.signal.as_mut()
    {
        *unused_instance_hours = None;
    }
    for (valid, missing, price) in [
        (target_request, target_missing_signal, target_price),
        (capacity_request, capacity_missing_signal, capacity_price),
    ] {
        let requests = [valid, missing];
        let prices = [Some(price), Some(price)];
        let contexts = [context(); 2];
        assert!(matches!(
            consume_batch_and_publish(&requests, &prices, &contexts),
            Err(
                inventory_assessment::waste::wbalancing03::BatchPublicationError::Batch(
                    inventory_assessment::waste::wbalancing03::BatchError::ConflictingEvidence { .. }
                )
            )
        ));
    }

    let requests = [
        target_request,
        target_missing_source,
        target_missing_interval,
        target_missing_scope,
        target_active,
        target_request,
        capacity_request,
        capacity_missing_source,
        capacity_missing_interval,
        capacity_missing_scope,
        capacity_active,
        capacity_conflict,
        capacity_request,
    ];
    let prices = requests
        .iter()
        .map(|request| {
            Some(if request.check == CheckId::UnattachedTargetGroup {
                target_price
            } else {
                capacity_price
            })
        })
        .collect::<Vec<_>>();
    let contexts = vec![context(); requests.len()];
    let target_before = consume(target_request, Some(target_price));
    let capacity_before = consume(capacity_request, Some(capacity_price));
    let batch = consume_batch_and_publish(&requests, &prices, &contexts)?;

    assert_eq!(batch.assessments.len(), 11);
    assert_eq!(batch.publications.len(), 2);
    let adverse_cases = [
        (
            target_missing_source,
            Decision::Unknown(UnknownReason::MissingSource),
        ),
        (
            target_missing_interval,
            Decision::Unknown(UnknownReason::MissingInterval),
        ),
        (
            target_missing_scope,
            Decision::Unknown(UnknownReason::MissingDependencyScope),
        ),
        (
            target_active,
            Decision::NoMatch(NoMatchReason::ActiveCounterexample),
        ),
        (
            capacity_missing_source,
            Decision::Unknown(UnknownReason::MissingSource),
        ),
        (
            capacity_missing_interval,
            Decision::Unknown(UnknownReason::MissingInterval),
        ),
        (
            capacity_missing_scope,
            Decision::Unknown(UnknownReason::MissingDependencyScope),
        ),
        (
            capacity_active,
            Decision::NoMatch(NoMatchReason::ActiveCounterexample),
        ),
        (
            capacity_conflict,
            Decision::Unknown(UnknownReason::ConflictingEvidence),
        ),
    ];
    for (request, expected) in adverse_cases {
        let row = row_for(&batch.assessments, &request)?;
        assert_eq!(row.decision, expected);
        assert_no_savings(row);
    }
    assert_eq!(
        *row_for(&batch.assessments, &target_request)?,
        target_before
    );
    assert_eq!(
        *row_for(&batch.assessments, &capacity_request)?,
        capacity_before
    );
    assert_eq!(consume(target_request, Some(target_price)), target_before);
    assert_eq!(
        consume(capacity_request, Some(capacity_price)),
        capacity_before
    );

    let target_context = context();
    let target_publication = consume_and_publish(
        target_request,
        Some(target_price),
        target_context.account,
        target_context.region,
        target_context.resource_id,
        target_context.evidence_reference,
    )?;
    let capacity_publication = consume_and_publish(
        capacity_request,
        Some(capacity_price),
        target_context.account,
        target_context.region,
        target_context.resource_id,
        target_context.evidence_reference,
    )?;
    assert!(batch.publications.contains(&target_publication));
    assert!(batch.publications.contains(&capacity_publication));

    let conflict_index = price_index(CheckId::UnusedCapacityReservation, "1")?;
    let conflict_date = ProductionPriceDate::new(2026, 12, 19)?;
    assert_eq!(
        resolve_price(
            capacity_conflict,
            &conflict_index,
            CAPACITY_SKU,
            REGION,
            conflict_date,
        ),
        Err(UnpricedReason::PriceEvidenceMismatch)
    );
    Ok(())
}

#[test]
fn stale_intervals_are_unknown_and_never_published() -> Result<(), Box<dyn Error>> {
    let target_request = target(24 * SCALE);
    let capacity_request = capacity(24 * SCALE, 4, 1)?;
    let target_index = price_index(CheckId::UnattachedTargetGroup, "3")?;
    let capacity_index = price_index(CheckId::UnusedCapacityReservation, "0.5")?;
    let stale_end = 1_000_000 + LOOKBACK_MS;
    let mut stale_target = target_request;
    stale_target.evidence.interval = Some(Interval {
        start_ms: stale_end - LOOKBACK_MS,
        end_ms: stale_end,
        complete: true,
    });
    let mut stale_capacity = capacity_request;
    stale_capacity.evidence.interval = stale_target.evidence.interval;
    for (request, price, stale_request, expected_amount, expected_usd_micros, index) in [
        (
            target_request,
            production_price(target_request, "3")?,
            stale_target,
            72 * SCALE,
            72_000_000,
            &target_index,
        ),
        (
            capacity_request,
            production_price(capacity_request, "0.5")?,
            stale_capacity,
            12 * SCALE,
            12_000_000,
            &capacity_index,
        ),
    ] {
        let context = context();
        let accepted = consume_batch_and_publish(&[request], &[Some(price)], &[context])?;
        assert_eq!(accepted.assessments.len(), 1);
        assert_priced(
            accepted.assessments[0],
            request,
            24 * SCALE,
            expected_amount,
        )?;
        assert_eq!(accepted.publications.len(), 1);
        let accepted_assessment = accepted.assessments[0];
        let accepted_publication = &accepted.publications[0];
        assert_eq!(accepted_assessment.id, request.check);
        assert_eq!(accepted_assessment.subject, request.evidence.subject);
        assert_publication(accepted_publication, expected_usd_micros, context, request);

        let stale = consume_batch_and_publish(&[stale_request], &[None], &[context])?;
        assert_eq!(stale.assessments.len(), 1);
        let stale_assessment = stale.assessments[0];
        assert_eq!(stale_assessment.id, request.check);
        assert_eq!(stale_assessment.subject, request.evidence.subject);
        assert_eq!(
            stale_assessment.decision,
            Decision::Unknown(UnknownReason::StaleInterval)
        );
        assert_no_savings(&stale_assessment);
        assert!(stale.publications.is_empty());

        let date = ProductionPriceDate::new(2026, 12, 19)?;
        assert_eq!(
            resolve_price(stale_request, index, sku(request.check), REGION, date),
            Err(UnpricedReason::PriceEvidenceMismatch)
        );
    }
    Ok(())
}

#[test]
fn threshold_sides_duplicates_and_protection_block_cleanup() -> Result<(), Box<dyn Error>> {
    let target_threshold = policy(CheckId::UnattachedTargetGroup).threshold;
    let target_at = target(target_threshold);
    let target_below = target(target_threshold - 1);
    let target_above = target(target_threshold + 1);
    let target_at_price = production_price(target_at, "1")?;
    let target_above_price = production_price(target_above, "1")?;
    assert_priced(
        consume(target_at, Some(target_at_price)),
        target_at,
        target_threshold,
        target_threshold,
    )?;
    assert_priced(
        consume(target_above, Some(target_above_price)),
        target_above,
        target_threshold + 1,
        target_threshold + 1,
    )?;
    let target_below_result = consume(target_below, Some(target_at_price));
    assert_eq!(
        target_below_result.decision,
        Decision::NoMatch(NoMatchReason::BelowThreshold)
    );
    assert_no_savings(&target_below_result);
    assert_eq!(
        consume_batch(
            &[target_at, target_at],
            &[Some(target_at_price), Some(target_at_price)],
        )?,
        vec![consume(target_at, Some(target_at_price))]
    );

    let capacity_threshold = policy(CheckId::UnusedCapacityReservation).threshold;
    let capacity_at = capacity(capacity_threshold, 4, 1)?;
    let capacity_below = capacity(capacity_threshold - 1, 4, 1)?;
    let capacity_above = capacity(capacity_threshold + 1, 4, 1)?;
    let capacity_at_price = production_price(capacity_at, "1")?;
    let capacity_above_price = production_price(capacity_above, "1")?;
    assert_priced(
        consume(capacity_at, Some(capacity_at_price)),
        capacity_at,
        capacity_threshold,
        capacity_threshold,
    )?;
    assert_priced(
        consume(capacity_above, Some(capacity_above_price)),
        capacity_above,
        capacity_threshold + 1,
        capacity_threshold + 1,
    )?;
    let capacity_below_result = consume(capacity_below, Some(capacity_at_price));
    assert_eq!(
        capacity_below_result.decision,
        Decision::NoMatch(NoMatchReason::BelowThreshold)
    );
    assert_no_savings(&capacity_below_result);
    assert_eq!(
        consume_batch(
            &[capacity_at, capacity_at],
            &[Some(capacity_at_price), Some(capacity_at_price)],
        )?,
        vec![consume(capacity_at, Some(capacity_at_price))]
    );

    for protection in [Protection::DeleteProtection, Protection::RetentionLock] {
        assert_protection(target_at, target_at_price, protection);
        assert_protection(capacity_at, capacity_at_price, protection);
    }
    Ok(())
}
