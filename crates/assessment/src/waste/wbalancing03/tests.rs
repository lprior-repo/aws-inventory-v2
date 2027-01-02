use super::*;
use crate::evidence::fact::EvidenceReference;
use crate::prices::p01::PriceDate as ProductionPriceDate;
use crate::prices::p02::{PriceIndex, ingest_offer_file};
use std::error::Error;

const ACCOUNT: &str = "123456789012";
const REGION: &str = "us-east-1";
const WEST_REGION: &str = "us-west-2";
const RESOURCE: &str = "lb-0abc123";
const LB_SKU: &str = "LB-HOURLY";
const ASSESSED: [u8; 32] = [91; 32];

fn evidence_reference() -> EvidenceReference {
    EvidenceReference::from_bytes(ASSESSED)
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

fn request(check: CheckId, signal: &Signal) -> Request {
    let (kind, id, source, unit) = match check {
        CheckId::UnattachedTargetGroup => (
            ResourceKind::TargetGroup,
            11,
            AwsSource::Elbv2DescribeTargetGroups,
            Unit::TargetGroupHours,
        ),
        CheckId::UnusedCapacityReservation => (
            ResourceKind::LoadBalancer,
            21,
            AwsSource::Elbv2DescribeLoadBalancers,
            Unit::LoadBalancerHours,
        ),
    };
    Request {
        check,
        evidence: Evidence {
            subject: Some(subject(kind, id)),
            interval: Some(interval()),
            source: Some(source),
            unit: Some(unit),
            provenance: Some(Provenance::AwsApi(41)),
            evidence_reference: ASSESSED,
            dependency_scope: Some(DependencyScope {
                scope: 77,
                complete: true,
            }),
            signal: Some(*signal),
            protection: Protection::None,
        },
    }
}

fn empty_listing() -> Option<Listing> {
    Some(Listing {
        count: 0,
        complete: true,
    })
}

fn target(listeners: Option<Listing>, rules: Option<Listing>, asgs: Option<Listing>) -> Request {
    request(
        CheckId::UnattachedTargetGroup,
        &Signal::TargetGroup {
            listeners,
            rules,
            asgs,
        },
    )
}

fn clean_target() -> Request {
    target(empty_listing(), empty_listing(), empty_listing())
}

fn balancer(units: u16, hours: i128, attached: u64) -> Request {
    request(
        CheckId::UnusedCapacityReservation,
        &Signal::LoadBalancer {
            reserved_units: Some(units),
            billed_reserved_hours: Some(hours),
            attached_targets: Some(attached),
            availability_reserve_units: Some(0),
        },
    )
}

fn no_rate<T>() -> Result<T, UnpricedReason> {
    Err(UnpricedReason::MissingRate)
}

fn quote_for(request: &Request, price_provenance: Provenance) -> Option<Quote> {
    let evidence = request.evidence;
    Some(Quote {
        check: request.check,
        subject: evidence.subject?,
        interval: evidence.interval?,
        source: evidence.source?,
        unit: evidence.unit?,
        provenance: evidence.provenance?,
        evidence_reference: evidence.evidence_reference,
        price_provenance,
        quantity: 10 * SCALE,
        amount_minor: 2_500_000_000,
        currency: *b"USD",
        rate_date: PriceDate {
            year: 2026,
            month: 12,
            day: 19,
        },
    })
}

fn clean_balancer() -> Request {
    balancer(1, 10 * SCALE, 0)
}

fn lb_document(region: &str, amount: &str, unit: &str, currency: &str) -> serde_json::Value {
    let offer = format!("{LB_SKU}.OnDemand");
    let rate = format!("{offer}.hourly");
    serde_json::json!({
        "formatVersion": "v1.0",
        "publicationDate": "2026-12-19T23:59:59Z",
        "products": {(LB_SKU): {"sku": LB_SKU, "attributes": {
            "regionCode": region,
            "servicecode": "AWSELB",
            "usagetype": "USE1-LoadBalancerUsage"
        }}},
        "terms": {"OnDemand": {(LB_SKU): {(offer.clone()): {
            "sku": LB_SKU,
            "offerTermCode": "OnDemand",
            "effectiveDate": "2026-12-01",
            "termAttributes": {},
            "priceDimensions": {(rate.clone()): {
                "rateCode": rate,
                "description": "hourly",
                "unit": unit,
                "beginRange": "0",
                "endRange": "Inf",
                "appliesTo": [],
                "pricePerUnit": {(currency): amount}
            }}
        }}}}
    })
}

fn index(region: &str, document: &serde_json::Value) -> Result<PriceIndex, Box<dyn Error>> {
    let bytes = serde_json::to_vec(document)?;
    let parsed_region = inventory_core::inventory::Region::parse(region)
        .map_err(|_| Box::<dyn Error>::from("price fixture region is invalid"))?;
    Ok(ingest_offer_file(
        inventory_fleet_core::Partition::Aws,
        parsed_region,
        &bytes,
    )?)
}

fn price_date() -> Result<ProductionPriceDate, Box<dyn Error>> {
    ProductionPriceDate::new(2026, 12, 19)
        .map_err(|_| Box::<dyn Error>::from("valid price date fixture rejected"))
}

fn priced(request: &Request, amount: &str) -> Result<ProductionPrice, Box<dyn Error>> {
    let document = lb_document(REGION, amount, "Hrs", "USD");
    let index = index(REGION, &document)?;
    resolve_price(*request, &index, LB_SKU, REGION, price_date()?)
        .map_err(|reason| Box::<dyn Error>::from(format!("price fixture rejected: {reason:?}")))
}

fn priced_amount(assessment: &Assessment) -> Option<i128> {
    match assessment.decision {
        Decision::Priced(component) => Some(component.amount_minor),
        Decision::Unpriced(_) | Decision::Unknown(_) | Decision::NoMatch(_) => None,
    }
}

fn with_interval(request: &Request, interval: &Interval) -> Request {
    let mut request = *request;
    request.evidence.interval = Some(*interval);
    request
}

#[test]
fn load_balancer_is_priced_from_billed_reserved_hours() -> Result<(), Box<dyn Error>> {
    let request = clean_balancer();
    let price = priced(&request, "0.025")?;
    let assessment = consume(request, Ok(price));
    assert_eq!(assessment.id, CheckId::UnusedCapacityReservation);
    assert_eq!(
        assessment.remediation,
        Remediation::ReviewReleaseUnusedCapacity
    );
    assert_eq!(priced_amount(&assessment), Some(2_500_000_000));
    Ok(())
}

#[test]
fn publication_writes_exact_usd_savings_and_rejects_mismatched_identity()
-> Result<(), Box<dyn Error>> {
    let request = clean_balancer();
    let price = priced(&request, "0.025")?;
    let context = PublicationContext {
        account: ACCOUNT,
        region: REGION,
        resource_id: RESOURCE,
        evidence_reference: evidence_reference(),
    };
    let publication = consume_and_publish(request, Ok(price), &context)?;
    assert_eq!(publication.usd_micros, 250_000);
    assert!(publication.csv.contains("0.25"));

    let wrong_account = consume_and_publish(
        request,
        Ok(price),
        &PublicationContext {
            account: "210987654321",
            ..context
        },
    );
    assert!(matches!(
        wrong_account,
        Err(PublicationError::AccountMismatch)
    ));
    let wrong_resource = consume_and_publish(
        request,
        Ok(price),
        &PublicationContext {
            resource_id: "lb-0abc124",
            ..context
        },
    );
    assert!(matches!(
        wrong_resource,
        Err(PublicationError::ResourceMismatch)
    ));
    let wrong_region = consume_and_publish(
        request,
        Ok(price),
        &PublicationContext {
            region: WEST_REGION,
            ..context
        },
    );
    assert!(matches!(
        wrong_region,
        Err(PublicationError::RegionMismatch)
    ));
    let wrong_evidence = consume_and_publish(
        request,
        Ok(price),
        &PublicationContext {
            evidence_reference: EvidenceReference::from_bytes([1; 32]),
            ..context
        },
    );
    assert!(matches!(
        wrong_evidence,
        Err(PublicationError::EvidenceReferenceMismatch)
    ));
    Ok(())
}

#[test]
fn target_group_is_free_and_never_priced() -> Result<(), Box<dyn Error>> {
    let request = clean_target();
    let assessment = consume(request, no_rate());
    assert_eq!(
        assessment.decision,
        Decision::Unpriced(UnpricedReason::FreeResource)
    );
    assert_eq!(
        assessment.remediation,
        Remediation::ReviewDeleteUnattachedTargetGroup
    );
    let document = lb_document(REGION, "0.025", "Hrs", "USD");
    let index = index(REGION, &document)?;
    assert_eq!(
        resolve_price(request, &index, LB_SKU, REGION, price_date()?),
        Err(UnpricedReason::FreeResource)
    );
    Ok(())
}

#[test]
fn any_active_target_group_reference_is_a_counterexample() {
    let active = Some(Listing {
        count: 1,
        complete: true,
    });
    for request in [
        target(active, empty_listing(), empty_listing()),
        target(empty_listing(), active, empty_listing()),
        target(empty_listing(), empty_listing(), active),
    ] {
        assert_eq!(
            consume(request, no_rate()).decision,
            Decision::NoMatch(NoMatchReason::ActiveCounterexample)
        );
    }
}

#[test]
fn attached_load_balancer_targets_are_a_counterexample() {
    assert_eq!(
        consume(balancer(1, 10 * SCALE, 2), no_rate()).decision,
        Decision::NoMatch(NoMatchReason::ActiveCounterexample)
    );
}

#[test]
fn incomplete_or_missing_reference_listings_are_not_proven_unused() {
    let incomplete = Some(Listing {
        count: 0,
        complete: false,
    });
    for request in [
        target(incomplete, empty_listing(), empty_listing()),
        target(empty_listing(), incomplete, empty_listing()),
        target(empty_listing(), empty_listing(), incomplete),
    ] {
        assert_eq!(
            consume(request, no_rate()).decision,
            Decision::Unknown(UnknownReason::IncompleteReferenceClosure)
        );
    }
    assert_eq!(
        consume(target(None, empty_listing(), empty_listing()), no_rate()).decision,
        Decision::Unknown(UnknownReason::MissingSignal)
    );
}

#[test]
fn reserved_quantity_edges_are_exact() {
    assert_eq!(
        consume(balancer(0, 10 * SCALE, 0), no_rate()).decision,
        Decision::Unknown(UnknownReason::InvalidQuantity)
    );
    assert_eq!(
        consume(balancer(1, -1, 0), no_rate()).decision,
        Decision::Unknown(UnknownReason::InvalidQuantity)
    );
    assert_eq!(
        consume(balancer(1, 720 * SCALE + 1, 0), no_rate()).decision,
        Decision::Unknown(UnknownReason::InvalidQuantity)
    );
    assert_eq!(
        consume(balancer(1, 0, 0), no_rate()).decision,
        Decision::Unknown(UnknownReason::ConflictingEvidence)
    );
    assert_eq!(
        consume(balancer(1, 720 * SCALE, 0), no_rate()).decision,
        Decision::Unpriced(UnpricedReason::MissingRate)
    );
}

#[test]
fn missing_evidence_fields_are_unknown_with_their_own_reason() {
    let cases: [(fn(&mut Request), UnknownReason); 7] = [
        (|r| r.evidence.subject = None, UnknownReason::MissingSubject),
        (
            |r| r.evidence.interval = None,
            UnknownReason::MissingInterval,
        ),
        (|r| r.evidence.source = None, UnknownReason::MissingSource),
        (|r| r.evidence.unit = None, UnknownReason::MissingUnit),
        (
            |r| r.evidence.provenance = None,
            UnknownReason::MissingProvenance,
        ),
        (
            |r| r.evidence.dependency_scope = None,
            UnknownReason::MissingDependencyScope,
        ),
        (|r| r.evidence.signal = None, UnknownReason::MissingSignal),
    ];
    for (clear, reason) in cases {
        let mut request = clean_balancer();
        clear(&mut request);
        assert_eq!(
            consume(request, no_rate()).decision,
            Decision::Unknown(reason)
        );
    }
}

#[test]
fn wrong_kind_source_unit_or_signal_is_not_eligible() {
    let mut wrong_subject = clean_target();
    wrong_subject.evidence.subject = Some(subject(ResourceKind::LoadBalancer, 11));
    let mut wrong_source = clean_target();
    wrong_source.evidence.source = Some(AwsSource::Elbv2DescribeLoadBalancers);
    let mut wrong_unit = clean_target();
    wrong_unit.evidence.unit = Some(Unit::LoadBalancerHours);
    let mut wrong_signal = clean_target();
    wrong_signal.evidence.signal = clean_balancer().evidence.signal;
    for request in [wrong_subject, wrong_source, wrong_unit, wrong_signal] {
        assert_eq!(
            consume(request, no_rate()).decision,
            Decision::NoMatch(NoMatchReason::NotEligible)
        );
    }
}

#[test]
fn unverified_provenance_and_dependency_scope_are_unknown() {
    let mut zero = clean_balancer();
    zero.evidence.provenance = Some(Provenance::AwsApi(0));
    let mut estimated = clean_balancer();
    estimated.evidence.provenance = Some(Provenance::Estimated(5));
    let mut incomplete = clean_balancer();
    incomplete.evidence.dependency_scope = Some(DependencyScope {
        scope: 77,
        complete: false,
    });
    let mut mismatched = clean_balancer();
    mismatched.evidence.dependency_scope = Some(DependencyScope {
        scope: 78,
        complete: true,
    });
    assert_eq!(
        consume(zero, no_rate()).decision,
        Decision::Unknown(UnknownReason::UnverifiedProvenance)
    );
    assert_eq!(
        consume(estimated, no_rate()).decision,
        Decision::Unknown(UnknownReason::UnverifiedProvenance)
    );
    assert_eq!(
        consume(incomplete, no_rate()).decision,
        Decision::Unknown(UnknownReason::IncompleteDependencyScope)
    );
    assert_eq!(
        consume(mismatched, no_rate()).decision,
        Decision::Unknown(UnknownReason::DependencyScopeMismatch)
    );
}

#[test]
fn interval_must_be_complete_ordered_exact_and_fresh() {
    let fresh = interval();
    let now = fresh.end_ms;
    let mut incomplete = fresh;
    incomplete.complete = false;
    let inverted = Interval {
        start_ms: fresh.end_ms,
        end_ms: fresh.start_ms,
        complete: true,
    };
    let short = Interval {
        start_ms: fresh.end_ms - 1,
        end_ms: fresh.end_ms,
        complete: true,
    };
    let empty = Interval {
        start_ms: fresh.end_ms,
        end_ms: fresh.end_ms,
        complete: true,
    };
    let case = |interval| {
        evaluate_at(
            &with_interval(&clean_balancer(), &interval),
            &no_rate(),
            Some(now),
        )
    };
    assert_eq!(
        case(incomplete).decision,
        Decision::Unknown(UnknownReason::IncompleteInterval)
    );
    assert_eq!(
        case(inverted).decision,
        Decision::Unknown(UnknownReason::InvalidInterval)
    );
    assert_eq!(
        case(empty).decision,
        Decision::Unknown(UnknownReason::InvalidInterval)
    );
    assert_eq!(
        case(short).decision,
        Decision::Unknown(UnknownReason::IntervalMismatch)
    );
    let fresh_balancer = with_interval(&clean_balancer(), &fresh);
    assert_eq!(
        evaluate_at(&fresh_balancer, &no_rate(), None).decision,
        Decision::Unknown(UnknownReason::StaleInterval)
    );
    assert_eq!(
        evaluate_at(
            &fresh_balancer,
            &no_rate(),
            Some(fresh.end_ms + LOOKBACK_MS + 1)
        )
        .decision,
        Decision::Unknown(UnknownReason::StaleInterval)
    );
    assert_eq!(
        evaluate_at(
            &fresh_balancer,
            &no_rate(),
            Some(fresh.end_ms + LOOKBACK_MS)
        )
        .decision,
        Decision::Unpriced(UnpricedReason::MissingRate)
    );
}

#[test]
fn missing_price_is_unpriced_never_zero() {
    assert_eq!(
        consume(clean_balancer(), no_rate()).decision,
        Decision::Unpriced(UnpricedReason::MissingRate)
    );
}

#[test]
fn zero_price_is_a_credible_zero_not_a_saving() -> Result<(), Box<dyn Error>> {
    let request = clean_balancer();
    let price = priced(&request, "0")?;
    assert_eq!(
        consume(request, Ok(price)).decision,
        Decision::Unpriced(UnpricedReason::CredibleZeroAmount)
    );
    Ok(())
}

#[test]
fn price_resolved_for_other_evidence_is_rejected() -> Result<(), Box<dyn Error>> {
    let request = clean_balancer();
    let price = priced(&request, "0.025")?;
    let mut other = request;
    other.evidence.evidence_reference = [7; 32];
    assert_eq!(
        consume(other, Ok(price)).decision,
        Decision::Unpriced(UnpricedReason::PriceEvidenceMismatch)
    );
    Ok(())
}

#[test]
fn protection_blocks_guidance_before_price_is_considered() -> Result<(), Box<dyn Error>> {
    let mut balancer = clean_balancer();
    let price = priced(&balancer, "0.025")?;
    balancer.evidence.protection = Protection::RetentionLock;
    let assessment = consume(balancer, Ok(price));
    assert_eq!(
        assessment.decision,
        Decision::Unpriced(UnpricedReason::ProtectionActive)
    );
    assert_eq!(
        assessment.remediation,
        Remediation::Blocked(Protection::RetentionLock)
    );

    let mut target = clean_target();
    target.evidence.protection = Protection::DeleteProtection;
    assert_eq!(
        consume(target, no_rate()).decision,
        Decision::Unpriced(UnpricedReason::ProtectionActive)
    );
    Ok(())
}

#[test]
fn resolve_price_rejects_sku_region_date_currency_unit_and_rate_term() -> Result<(), Box<dyn Error>>
{
    let request = clean_balancer();
    let document = lb_document(REGION, "0.025", "Hrs", "USD");
    let good = index(REGION, &document)?;
    let other_region = index(
        WEST_REGION,
        &lb_document(WEST_REGION, "0.025", "Hrs", "USD"),
    )?;
    let future = ProductionPriceDate::new(2026, 12, 20)
        .map_err(|_| Box::<dyn Error>::from("valid date fixture rejected"))?;

    assert_eq!(
        resolve_price(request, &good, "OTHER-SKU", REGION, price_date()?),
        Err(UnpricedReason::WrongSku)
    );
    assert_eq!(
        resolve_price(request, &good, LB_SKU, WEST_REGION, price_date()?),
        Err(UnpricedReason::PriceRegionMismatch)
    );
    assert_eq!(
        resolve_price(request, &other_region, LB_SKU, REGION, price_date()?),
        Err(UnpricedReason::PriceSkuRegionMismatch)
    );
    assert_eq!(
        resolve_price(request, &good, LB_SKU, REGION, future),
        Err(UnpricedReason::PriceDateMismatch)
    );
    let eur = index(REGION, &lb_document(REGION, "0.025", "Hrs", "EUR"))?;
    assert_eq!(
        resolve_price(request, &eur, LB_SKU, REGION, price_date()?),
        Err(UnpricedReason::PriceCurrencyMismatch)
    );
    let gigabytes = index(REGION, &lb_document(REGION, "0.025", "GB", "USD"))?;
    assert_eq!(
        resolve_price(request, &gigabytes, LB_SKU, REGION, price_date()?),
        Err(UnpricedReason::PriceUnitMismatch)
    );
    let mut reserved_only = lb_document(REGION, "0.025", "Hrs", "USD");
    let renamed = reserved_only["terms"]["OnDemand"].clone();
    reserved_only["terms"] = serde_json::json!({"Reserved": renamed});
    let reserved = index(REGION, &reserved_only)?;
    assert_eq!(
        resolve_price(request, &reserved, LB_SKU, REGION, price_date()?),
        Err(UnpricedReason::PriceRejected)
    );
    Ok(())
}

#[test]
fn inexact_rate_times_hours_is_price_rejected_through_consume() -> Result<(), Box<dyn Error>> {
    let request = balancer(1, 7, 0);
    let document = lb_document(REGION, "0.0000000003", "Hrs", "USD");
    let index = index(REGION, &document)?;
    let rejected = resolve_price(request, &index, LB_SKU, REGION, price_date()?);
    assert_eq!(rejected, Err(UnpricedReason::PriceRejected));
    assert_eq!(
        consume(request, rejected).decision,
        Decision::Unpriced(UnpricedReason::PriceRejected)
    );
    Ok(())
}

#[test]
fn duplicate_on_demand_rates_are_price_rejected_not_missing_rate() -> Result<(), Box<dyn Error>> {
    let request = clean_balancer();
    let offer = format!("{LB_SKU}.OnDemand");
    let mut document = lb_document(REGION, "0.025", "Hrs", "USD");
    let duplicate = format!("{offer}.hourly2");
    let hourly = format!("{offer}.hourly");
    let terms = &mut document["terms"]["OnDemand"][LB_SKU][offer.as_str()];
    let mut dimension = terms["priceDimensions"][hourly.as_str()].clone();
    dimension["rateCode"] = serde_json::Value::from(duplicate.as_str());
    terms["priceDimensions"][duplicate.as_str()] = dimension;
    let index = index(REGION, &document)?;
    let rejected = resolve_price(request, &index, LB_SKU, REGION, price_date()?);
    assert_eq!(rejected, Err(UnpricedReason::PriceRejected));
    assert_eq!(
        consume(request, rejected).decision,
        Decision::Unpriced(UnpricedReason::PriceRejected)
    );
    let batch = consume_batch(&[request], &[rejected])?;
    assert_eq!(
        batch[0].decision,
        Decision::Unpriced(UnpricedReason::PriceRejected)
    );
    Ok(())
}

#[test]
fn batch_collapses_identical_rows_and_rejects_conflicting_duplicates() -> Result<(), Box<dyn Error>>
{
    let request = clean_balancer();
    let rows = consume_batch(&[request, request], &[no_rate(), no_rate()])?;
    assert_eq!(rows.len(), 1);

    let mut other = request;
    other.evidence.evidence_reference = [7; 32];
    assert!(matches!(
        consume_batch(&[request, other], &[no_rate(), no_rate()]),
        Err(BatchError::ConflictingEvidence { .. })
    ));
    assert!(matches!(
        consume_batch(&[request], &[]),
        Err(BatchError::LengthMismatch)
    ));
    let too_many = vec![request; MAX_BATCH_INPUTS + 1];
    let no_prices = vec![no_rate(); MAX_BATCH_INPUTS + 1];
    assert!(matches!(
        consume_batch(&too_many, &no_prices),
        Err(BatchError::TooManyInputs)
    ));
    Ok(())
}

#[test]
fn batch_publication_publishes_one_priced_load_balancer() -> Result<(), Box<dyn Error>> {
    let request = clean_balancer();
    let price = priced(&request, "0.025")?;
    let context = PublicationContext {
        account: ACCOUNT,
        region: REGION,
        resource_id: RESOURCE,
        evidence_reference: evidence_reference(),
    };
    let batch = consume_batch_and_publish(
        &[request, request],
        &[Ok(price), Ok(price)],
        &[context, context],
    )?;
    assert_eq!(batch.assessments.len(), 1);
    assert_eq!(batch.publications.len(), 1);
    assert!(matches!(
        consume_batch_and_publish(&[request, request], &[Ok(price), Ok(price)], &[context]),
        Err(BatchPublicationError::ContextCountMismatch)
    ));
    Ok(())
}

#[test]
fn missing_load_balancer_fields_are_unknown_never_priced() -> Result<(), Box<dyn Error>> {
    let base = clean_balancer();
    let price = priced(&base, "0.025")?;
    let missing = [
        Signal::LoadBalancer {
            reserved_units: None,
            billed_reserved_hours: Some(10 * SCALE),
            attached_targets: Some(0),
            availability_reserve_units: Some(0),
        },
        Signal::LoadBalancer {
            reserved_units: Some(1),
            billed_reserved_hours: None,
            attached_targets: Some(0),
            availability_reserve_units: Some(0),
        },
        Signal::LoadBalancer {
            reserved_units: Some(1),
            billed_reserved_hours: Some(10 * SCALE),
            attached_targets: None,
            availability_reserve_units: Some(0),
        },
        Signal::LoadBalancer {
            reserved_units: Some(1),
            billed_reserved_hours: Some(10 * SCALE),
            attached_targets: Some(0),
            availability_reserve_units: None,
        },
    ];
    for signal in missing {
        let mut request = base;
        request.evidence.signal = Some(signal);
        assert_eq!(
            consume(request, Ok(price)).decision,
            Decision::Unknown(UnknownReason::MissingSignal)
        );
    }
    Ok(())
}

#[test]
fn availability_reserve_is_excluded_from_unused_capacity() -> Result<(), Box<dyn Error>> {
    let base = clean_balancer();
    let price = priced(&base, "0.025")?;
    let with_reserve = |units: u16, hours: i128, availability: u16| {
        let mut request = base;
        request.evidence.signal = Some(Signal::LoadBalancer {
            reserved_units: Some(units),
            billed_reserved_hours: Some(hours),
            attached_targets: Some(0),
            availability_reserve_units: Some(availability),
        });
        request
    };
    assert_eq!(
        consume(with_reserve(1, 10 * SCALE, 1), Ok(price)).decision,
        Decision::NoMatch(NoMatchReason::NotEligible)
    );
    assert_eq!(
        consume(with_reserve(1, 10 * SCALE, 2), Ok(price)).decision,
        Decision::Unknown(UnknownReason::ConflictingEvidence)
    );
    assert_eq!(
        consume(with_reserve(2, 20 * SCALE, 1), Ok(price)).decision,
        Decision::Unknown(UnknownReason::ConflictingEvidence)
    );
    assert!(matches!(
        consume(with_reserve(1, 10 * SCALE, 0), Ok(price)).decision,
        Decision::Priced(_)
    ));
    Ok(())
}

#[test]
fn freshness_is_exact_at_the_lookback_edge_and_rejects_future_intervals() {
    let now = 1_800_000_000_000_u64;
    let fresh_cases = [
        (
            clean_balancer(),
            Decision::Unpriced(UnpricedReason::MissingRate),
        ),
        (
            clean_target(),
            Decision::Unpriced(UnpricedReason::FreeResource),
        ),
    ];
    for (base, fresh_decision) in fresh_cases {
        let decide = |end_ms: u64| {
            let interval = Interval {
                start_ms: end_ms - LOOKBACK_MS,
                end_ms,
                complete: true,
            };
            evaluate_at(&with_interval(&base, &interval), &no_rate(), Some(now)).decision
        };
        assert_eq!(decide(now - LOOKBACK_MS), fresh_decision);
        assert_eq!(decide(now), fresh_decision);
        assert_eq!(
            decide(now - LOOKBACK_MS - 1),
            Decision::Unknown(UnknownReason::StaleInterval)
        );
        assert_eq!(
            decide(now + 1),
            Decision::Unknown(UnknownReason::StaleInterval)
        );
    }
}

#[test]
fn batch_accepts_exactly_the_maximum_input_count() -> Result<(), Box<dyn Error>> {
    let request = clean_balancer();
    let requests = vec![request; MAX_BATCH_INPUTS];
    let prices = vec![no_rate(); MAX_BATCH_INPUTS];
    assert_eq!(consume_batch(&requests, &prices)?.len(), 1);

    let price = priced(&request, "0.025")?;
    let context = PublicationContext {
        account: ACCOUNT,
        region: REGION,
        resource_id: RESOURCE,
        evidence_reference: evidence_reference(),
    };
    let batch = consume_batch_and_publish(
        &requests,
        &vec![Ok(price); MAX_BATCH_INPUTS],
        &vec![context; MAX_BATCH_INPUTS],
    )?;
    assert_eq!(batch.publications.len(), 1);
    Ok(())
}

#[test]
fn unverified_price_provenance_is_unpriced_even_for_a_valid_quote() -> Result<(), Box<dyn Error>> {
    let interval = interval();
    let request = with_interval(&clean_balancer(), &interval);
    let quote =
        |provenance| quote_for(&request, provenance).ok_or("request evidence is incomplete");
    assert_eq!(
        evaluate_at(
            &request,
            &Ok(quote(Provenance::AwsPrice(0))?),
            Some(interval.end_ms)
        )
        .decision,
        Decision::Unpriced(UnpricedReason::MissingPriceProvenance)
    );
    assert_eq!(
        evaluate_at(
            &request,
            &Ok(quote(Provenance::Estimated(1))?),
            Some(interval.end_ms)
        )
        .decision,
        Decision::Unpriced(UnpricedReason::MissingPriceProvenance)
    );
    assert!(matches!(
        evaluate_at(
            &request,
            &Ok(quote(Provenance::AwsPrice(1))?),
            Some(interval.end_ms)
        )
        .decision,
        Decision::Priced(_)
    ));
    Ok(())
}
