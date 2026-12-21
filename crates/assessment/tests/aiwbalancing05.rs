use std::{error::Error, fmt::Debug};

use inventory_assessment::prices::p02::{PriceIndex, ingest_offer_file};
use inventory_assessment::waste::wbalancing05::{
    Assessment, BalancingReport, CheckId, Decision, EvidenceScope, Interval, Item, MONEY_SCALE,
    NotAssessedReason, Observation, Pricing, Protection, Provenance, RateDate, RateVerification,
    RegionBinding, Remediation, Signal, UnpricedReason, assess_priced_report,
};
use inventory_core::inventory::Region;
use inventory_fleet_core::Partition;

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

const REGION_NAME: &str = "us-east-1";
const RATE_DATE: RateDate = RateDate::new(2026, 12, 19);
const INTERVAL: Interval = Interval {
    start_ms: 1_797_638_400_000,
    end_ms: 1_798_243_200_000,
    complete: true,
    date: RATE_DATE,
};
const PROVENANCE: Provenance = Provenance {
    evidence_id: 41,
    scope_digest: 42,
    observation_digest: 43,
};

// This is an AWS Price List offer document, not a synthetic Price value. The
// production adapter must resolve its rate and provenance through the public
// consumer before any publication is emitted.
const OFFER: &str = r#"{"formatVersion":"v1.0","publicationDate":"2026-12-19T00:00:00Z","products":{"ELB":{"sku":"ELB","attributes":{"regionCode":"us-east-1","servicecode":"AWSELB","usagetype":"LoadBalancerUsage"}}},"terms":{"OnDemand":{"ELB":{"ELB.VALID":{"sku":"ELB","offerTermCode":"VALID","effectiveDate":"2026-01-01","termAttributes":{},"priceDimensions":{"ELB.VALID.hourly":{"rateCode":"ELB.VALID.hourly","description":"hourly","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.0000000025"}}}}}}}}"#;

fn require(condition: bool, context: &'static str) -> TestResult {
    if condition {
        Ok(())
    } else {
        Err(format!("{context}").into())
    }
}

fn require_eq<T>(actual: &T, expected: &T, context: &'static str) -> TestResult
where
    T: PartialEq + Debug + ?Sized,
{
    if actual == expected {
        Ok(())
    } else {
        Err(format!("{context}: actual {actual:?}, expected {expected:?}").into())
    }
}

fn offer_index() -> TestResult<PriceIndex> {
    let region = Region::parse(REGION_NAME)?;
    Ok(ingest_offer_file(Partition::Aws, region, OFFER.as_bytes())?)
}

fn assess(
    observations: &[Observation<u64>],
    index: &PriceIndex,
) -> Result<BalancingReport<u64>, String> {
    assess_priced_report(observations, index).map_err(|error| format!("{error:?}"))
}

fn observation(id: CheckId, subject: u64) -> TestResult<Observation<u64>> {
    let region = Region::parse(REGION_NAME)?;
    let region = RegionBinding::from_region(&region).ok_or("invalid fixture region")?;
    let core = id.core();
    Ok(Observation {
        id,
        subject,
        region,
        kind: core.kind,
        source: Some(core.source),
        dependency_source: Some(core.dependency_source),
        provenance: Some(PROVENANCE),
        interval: Some(INTERVAL),
        scope: EvidenceScope::Complete,
        signal: Some(Signal {
            unit: core.unit,
            state: core.state,
            count: core.threshold,
            billable_quantity_scaled: Some(MONEY_SCALE),
            active_counterexample: false,
        }),
        protection: Protection::None,
    })
}

fn only_item<'a>(report: &'a BalancingReport<u64>) -> TestResult<&'a Item<u64>> {
    require_eq(&report.items.len(), &1, "expected exactly one report item")?;
    Ok(report.items.get(0).ok_or("missing report item")?)
}

fn assessed<'a>(item: &'a Item<u64>) -> TestResult<&'a Assessment<u64>> {
    match item {
        Item::Assessed(assessment) => Ok(assessment),
        other => Err(format!("expected assessed item, got {other:?}").into()),
    }
}

#[test]
fn public_report_isolates_both_deployed_ids_and_real_price_provenance() -> TestResult {
    let index = offer_index()?;
    let listener = observation(CheckId::UnreferencedSharedListener, 77)?;
    let duplicate = observation(CheckId::DuplicateOverlappingLoadBalancer, 78)?;
    let report = assess(&[listener, duplicate], &index)?;

    require_eq(
        &report.items.len(),
        &2,
        "both deployed IDs must be isolated",
    )?;
    require_eq(
        &report.recommended_savings_minor,
        &25,
        "only the duplicate component contributes savings",
    )?;

    let listener_item = report
        .items
        .iter()
        .find(|item| item.id() == CheckId::UnreferencedSharedListener)
        .ok_or("missing listener item")?;
    let listener_assessment = assessed(listener_item)?;
    require_eq(
        &listener_assessment.id,
        &CheckId::UnreferencedSharedListener,
        "listener ID",
    )?;
    require_eq(&listener_assessment.subject, &77, "listener subject")?;
    require_eq(
        &listener_assessment.evidence,
        &listener,
        "listener evidence",
    )?;
    require_eq(
        &listener_assessment.pricing,
        &Pricing::Unpriced(UnpricedReason::NoAvoidableCharge),
        "listener must remain explicitly unpriced",
    )?;
    require_eq(
        &listener_assessment.decision,
        &Decision::NotAssessed,
        "listener decision",
    )?;
    require_eq(&listener_item.amount_minor(), &None, "listener amount")?;
    require(
        listener_item.publication().is_none(),
        "listener publication",
    )?;

    let duplicate_item = report
        .items
        .iter()
        .find(|item| item.id() == CheckId::DuplicateOverlappingLoadBalancer)
        .ok_or("missing duplicate item")?;
    let duplicate_assessment = assessed(duplicate_item)?;
    require_eq(
        &duplicate_assessment.id,
        &CheckId::DuplicateOverlappingLoadBalancer,
        "duplicate ID",
    )?;
    require_eq(&duplicate_assessment.subject, &78, "duplicate subject")?;
    require_eq(
        &duplicate_assessment.evidence,
        &duplicate,
        "duplicate evidence",
    )?;
    require_eq(
        &duplicate_assessment.decision,
        &Decision::RemediationRecommended,
        "duplicate decision",
    )?;
    require_eq(
        &duplicate_item.amount_minor(),
        &Some(25),
        "duplicate amount",
    )?;
    match duplicate_assessment.pricing {
        Pricing::Priced(price) => {
            require_eq(
                &price.id,
                &CheckId::DuplicateOverlappingLoadBalancer,
                "price ID",
            )?;
            require_eq(&price.subject, &78, "price subject")?;
            require_eq(&price.amount_minor, &25, "resolved price amount")?;
            require_eq(&price.quantity_scaled, &MONEY_SCALE, "resolved quantity")?;
        }
        other => return Err(format!("expected a resolved duplicate price, got {other:?}").into()),
    }
    let publication = duplicate_item.publication().ok_or("missing publication")?;
    require_eq(
        &publication.id,
        &CheckId::DuplicateOverlappingLoadBalancer,
        "publication ID",
    )?;
    require_eq(&publication.subject, &78, "publication subject")?;
    require_eq(&publication.amount_minor, &25, "publication amount")?;
    require_eq(
        &publication.rate_provenance.verification(),
        &RateVerification::Verified,
        "publication rate verification",
    )?;
    require_eq(
        &duplicate_assessment.remediation(),
        &Some(Remediation::ReviewAndConsolidateDuplicateLoadBalancer),
        "duplicate remediation",
    )?;
    Ok(())
}

#[test]
fn public_duplicate_consumer_repeats_and_recovers_without_stale_publication() -> TestResult {
    let index = offer_index()?;
    let valid = observation(CheckId::DuplicateOverlappingLoadBalancer, 91)?;
    let valid_report = assess(&[valid], &index)?;
    let repeated_report = assess(&[valid], &index)?;
    require_eq(&repeated_report, &valid_report, "repeat result")?;

    let valid_item = only_item(&valid_report)?;
    require_eq(
        &valid_item.id(),
        &CheckId::DuplicateOverlappingLoadBalancer,
        "valid item ID",
    )?;
    require_eq(valid_item.subject(), &91, "valid item subject")?;
    let region = valid_item.region();
    require_eq(&region.as_str(), &REGION_NAME, "valid item region")?;
    let valid_assessment = assessed(valid_item)?;
    require_eq(&valid_assessment.evidence, &valid, "valid evidence")?;
    require_eq(
        &valid_assessment.decision,
        &Decision::RemediationRecommended,
        "valid decision",
    )?;
    let valid_publication = valid_item
        .publication()
        .ok_or("missing valid publication")?;
    require_eq(&valid_publication.subject, &91, "valid publication subject")?;
    require_eq(
        &valid_publication.amount_minor,
        &25,
        "valid publication amount",
    )?;

    let mut missing_interval = valid;
    missing_interval.interval = None;
    let adverse_report = assess(&[missing_interval], &index)?;
    require_eq(
        &adverse_report.recommended_savings_minor,
        &0,
        "adverse savings",
    )?;
    let adverse_item = only_item(&adverse_report)?;
    match adverse_item {
        Item::Unknown {
            id,
            subject,
            reason,
            ..
        } => {
            require_eq(id, &CheckId::DuplicateOverlappingLoadBalancer, "adverse ID")?;
            require_eq(subject, &91, "adverse subject")?;
            require_eq(
                reason,
                &NotAssessedReason::MissingInterval,
                "adverse reason",
            )?;
        }
        other => return Err(format!("expected unknown adverse item, got {other:?}").into()),
    }
    require_eq(&adverse_item.amount_minor(), &None, "adverse amount")?;
    require(adverse_item.publication().is_none(), "adverse publication")?;

    let mut active = valid;
    let mut signal = active.signal.ok_or("missing signal fixture")?;
    signal.active_counterexample = true;
    active.signal = Some(signal);
    let active_report = assess(&[active], &index)?;
    require(
        active_report.items.is_empty(),
        "active counterexample must not match",
    )?;
    require_eq(
        &active_report.recommended_savings_minor,
        &0,
        "active counterexample savings",
    )?;

    let recovered_report = assess(&[valid], &index)?;
    require_eq(&recovered_report, &valid_report, "recovery result")?;
    require(
        only_item(&recovered_report)?.publication().is_some(),
        "recovery publication",
    )?;
    Ok(())
}

#[test]
fn public_thresholds_and_duplicate_projection_keep_the_boundary() -> TestResult {
    let index = offer_index()?;
    let duplicate = observation(CheckId::DuplicateOverlappingLoadBalancer, 101)?;
    let exact_report = assess(&[duplicate], &index)?;
    require_eq(
        &exact_report.recommended_savings_minor,
        &25,
        "exact duplicate threshold",
    )?;
    require_eq(
        &only_item(&exact_report)?.id(),
        &CheckId::DuplicateOverlappingLoadBalancer,
        "exact duplicate ID",
    )?;

    let mut below = duplicate;
    let mut signal = below.signal.ok_or("missing signal fixture")?;
    signal.count = 0;
    below.signal = Some(signal);
    let below_report = assess(&[below], &index)?;
    require(below_report.items.is_empty(), "below duplicate threshold")?;
    require_eq(
        &below_report.recommended_savings_minor,
        &0,
        "below duplicate threshold savings",
    )?;

    let listener = observation(CheckId::UnreferencedSharedListener, 102)?;
    let mut listener_above = listener;
    let mut signal = listener_above.signal.ok_or("missing signal fixture")?;
    signal.count = 1;
    listener_above.signal = Some(signal);
    let listener_report = assess(&[listener_above], &index)?;
    require(listener_report.items.is_empty(), "above listener threshold")?;
    require_eq(
        &listener_report.recommended_savings_minor,
        &0,
        "above listener threshold savings",
    )?;

    let duplicate_report = assess(&[duplicate, duplicate], &index)?;
    require_eq(
        &duplicate_report.items.len(),
        &1,
        "duplicate evidence collapses",
    )?;
    require_eq(
        &duplicate_report.recommended_savings_minor,
        &25,
        "duplicate evidence savings",
    )?;
    require_eq(
        &only_item(&duplicate_report)?.id(),
        &CheckId::DuplicateOverlappingLoadBalancer,
        "duplicate evidence ID",
    )?;
    Ok(())
}

#[test]
fn public_exclusions_block_guidance_and_publication_without_hiding_price() -> TestResult {
    let index = offer_index()?;
    let duplicate = observation(CheckId::DuplicateOverlappingLoadBalancer, 111)?;
    for (protection, expected_decision) in [
        (Protection::Protected, Decision::Protected),
        (Protection::RetentionLocked, Decision::RetentionBlocked),
    ] {
        let mut evidence = duplicate;
        evidence.protection = protection;
        let report = assess(&[evidence], &index)?;
        let item = only_item(&report)?;
        let assessment = assessed(item)?;
        require_eq(
            &assessment.decision,
            &expected_decision,
            "exclusion decision",
        )?;
        require_eq(&assessment.remediation(), &None, "exclusion remediation")?;
        require_eq(&item.amount_minor(), &Some(25), "exclusion price")?;
        require_eq(&report.recommended_savings_minor, &0, "exclusion savings")?;
        require(item.publication().is_none(), "exclusion publication")?;
    }
    Ok(())
}
