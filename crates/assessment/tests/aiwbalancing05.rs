use std::{error::Error, fmt::Debug};

use inventory_assessment::prices::p02::{PriceIndex, ingest_offer_file};
use inventory_assessment::waste::wbalancing05::{
    Assessment, BalancingLog, BalancingLogError, BalancingReport, CheckId, Decision,
    EvidenceReference, EvidenceScope, Interval, Item, LoadBalancerConfiguration,
    LoadBalancerScheme, MONEY_SCALE, NotAssessedReason, Observation, PairOwnership, Pricing,
    Protection, Provenance, RateDate, RegionBinding, ScopedObservation, Signal, UnpricedReason,
    assess_priced_report,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_fleet_core::Partition;

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

const REGION_NAME: &str = "us-east-1";
const RATE_DATE: RateDate = RateDate::new(2026, 12, 19);
const INTERVAL: Interval = Interval {
    start_ms: 1_797_638_400_000,
    end_ms: 1_800_230_400_000,
    complete: true,
    date: RATE_DATE,
};
const PROVENANCE: Provenance = Provenance {
    evidence_id: 41,
    scope_digest: 42,
    observation_digest: 43,
};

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

trait FixturePair: Copy {
    fn pair(subject: Self) -> Option<(Self, Self)>;
}

impl FixturePair for u64 {
    fn pair(subject: Self) -> Option<(Self, Self)> {
        Some((subject, subject.saturating_add(1)))
    }
}

impl FixturePair for &ResourceId {
    fn pair(_subject: Self) -> Option<(Self, Self)> {
        None
    }
}

fn observation<S: FixturePair>(id: CheckId, subject: S) -> TestResult<Observation<S>> {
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
            listener_references: (id == CheckId::UnreferencedSharedListener).then_some(
                inventory_assessment::waste::wbalancing05::ListenerReferenceEvidence {
                    rule_count: Some(0),
                    target_count: Some(0),
                    service_count: Some(0),
                    owner_verified: Some(true),
                    shared: false,
                    health_check: false,
                },
            ),
            duplicate_pair: if id == CheckId::DuplicateOverlappingLoadBalancer {
                S::pair(subject).map(|(first_load_balancer, second_load_balancer)| {
                    inventory_assessment::waste::wbalancing05::DuplicatePairEvidence {
                        first_load_balancer,
                        second_load_balancer,
                        first_configuration: Some(LoadBalancerConfiguration {
                            scheme: LoadBalancerScheme::InternetFacing,
                            availability_zones_digest: [1; 32],
                            listener_rules_digest: [2; 32],
                            target_set_digest: [3; 32],
                        }),
                        second_configuration: Some(LoadBalancerConfiguration {
                            scheme: LoadBalancerScheme::InternetFacing,
                            availability_zones_digest: [1; 32],
                            listener_rules_digest: [2; 32],
                            target_set_digest: [3; 32],
                        }),
                        configuration_window: Some(INTERVAL),
                        ownership: PairOwnership::Redundant,
                    }
                })
            } else {
                None
            },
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

fn resource_for_kind(id: &str, account: &str, region: &str, kind: &str) -> TestResult<ResourceKey> {
    Ok(ResourceKey {
        account: AccountId::parse(account)?,
        region: Region::parse(region)?,
        kind: Kind::parse(kind)?,
        id: ResourceId::parse(id)?,
    })
}

fn resource(id: &str, account: &str, region: &str) -> TestResult<ResourceKey> {
    resource_for_kind(id, account, region, "AWS::ElasticLoadBalancingV2::Listener")
}

#[test]
fn scoped_log_binds_subject_and_rejects_mixed_scope() -> TestResult {
    let account = AccountId::parse("123456789012")?;
    let region = Region::parse(REGION_NAME)?;
    let scoped_resource = resource("listener-7", "123456789012", REGION_NAME)?;
    let base_observation = observation(CheckId::UnreferencedSharedListener, &scoped_resource.id)?;
    let reference = EvidenceReference::from_bytes([9; 32]);
    let mut log = BalancingLog::new(account.clone(), region.clone());
    let scoped = ScopedObservation {
        resource: &scoped_resource,
        observation: base_observation,
        evidence_reference: reference,
        observed_at_ms: 1_797_638_400_000,
    };
    let result = log.record(scoped, None)?;
    require(result.is_some(), "matched evidence records a finding")?;
    let duplicate = ScopedObservation {
        resource: &scoped_resource,
        observation: base_observation,
        evidence_reference: reference,
        observed_at_ms: 1_797_638_400_000,
    };
    require(
        matches!(
            log.record(duplicate, None)?,
            Some(inventory_assessment::evidence::fact::DedupOutcome::Duplicate { .. })
        ),
        "same scoped evidence deduplicates in the finding log",
    )?;
    let reference_updated = ScopedObservation {
        resource: &scoped_resource,
        observation: base_observation,
        evidence_reference: EvidenceReference::from_bytes([10; 32]),
        observed_at_ms: 1_797_638_400_000,
    };
    require(
        matches!(
            log.record(reference_updated, None)?,
            Some(inventory_assessment::evidence::fact::DedupOutcome::Replaced { .. })
        ),
        "new evidence source updates the scoped finding",
    )?;
    require_eq(&log.len(), &1, "one account-region finding")?;
    let finding = log.entries().first().ok_or("missing finding")?;
    require_eq(
        finding.subject_key(),
        scoped_resource.id.as_str().as_bytes(),
        "finding subject key equals resource ID",
    )?;
    require_eq(
        &finding.selected_context().scope(),
        &inventory_assessment::evidence::fact::ResourceScope::Known(
            inventory_assessment::evidence::fact::ScopeId::new(
                format!("aws/{}/{}", account.as_str(), region.as_str()).as_bytes(),
            )?,
        ),
        "finding context is scoped to account and region",
    )?;

    let other_region = Region::parse("us-west-2")?;
    let foreign = resource_for_kind(
        "listener-8",
        "123456789012",
        "us-west-2",
        "AWS::ElasticLoadBalancingV2::Listener",
    )?;
    let mut foreign_observation = observation(CheckId::UnreferencedSharedListener, &foreign.id)?;
    foreign_observation.region =
        RegionBinding::from_region(&other_region).ok_or("invalid test region")?;
    let foreign_input = ScopedObservation {
        resource: &foreign,
        observation: foreign_observation,
        evidence_reference: reference,
        observed_at_ms: 1_797_638_400_000,
    };
    require(
        matches!(
            log.record(foreign_input, None),
            Err(BalancingLogError::MixedRegion)
        ),
        "mixed region is a typed scope error",
    )?;
    let wrong_kind = resource_for_kind(
        "listener-wrong-kind",
        "123456789012",
        REGION_NAME,
        "AWS::ElasticLoadBalancingV2::LoadBalancer",
    )?;
    let wrong_kind_observation = observation(CheckId::UnreferencedSharedListener, &wrong_kind.id)?;
    let wrong_kind_input = ScopedObservation {
        resource: &wrong_kind,
        observation: wrong_kind_observation,
        evidence_reference: reference,
        observed_at_ms: 1_797_638_400_000,
    };
    require(
        matches!(
            log.record(wrong_kind_input, None),
            Err(BalancingLogError::ResourceKindMismatch)
        ),
        "resource kind is bound to the check policy",
    )?;
    let mut wrong_region_observation = base_observation;
    wrong_region_observation.region =
        RegionBinding::from_region(&other_region).ok_or("invalid test region")?;
    let wrong_region_input = ScopedObservation {
        resource: &scoped_resource,
        observation: wrong_region_observation,
        evidence_reference: reference,
        observed_at_ms: 1_797_638_400_000,
    };
    require(
        matches!(
            log.record(wrong_region_input, None),
            Err(BalancingLogError::ObservationRegionMismatch)
        ),
        "observation region must match its scoped resource",
    )?;
    let foreign_account = AccountId::parse("210987654321")?;
    let other_account = resource("listener-9", foreign_account.as_str(), REGION_NAME)?;
    let other_observation = observation(CheckId::UnreferencedSharedListener, &other_account.id)?;
    let other_input = ScopedObservation {
        resource: &other_account,
        observation: other_observation,
        evidence_reference: reference,
        observed_at_ms: 1_797_638_400_000,
    };
    require(
        matches!(
            log.record(other_input, None),
            Err(BalancingLogError::MixedAccount)
        ),
        "mixed account is a typed scope error",
    )?;
    let mismatched = resource("listener-10", "123456789012", REGION_NAME)?;
    let different_subject = ResourceId::parse("different-listener")?;
    let mismatched_observation =
        observation(CheckId::UnreferencedSharedListener, &different_subject)?;
    let mismatched_input = ScopedObservation {
        resource: &mismatched,
        observation: mismatched_observation,
        evidence_reference: reference,
        observed_at_ms: 1_797_638_400_000,
    };
    require(
        matches!(
            log.record(mismatched_input, None),
            Err(BalancingLogError::SubjectMismatch)
        ),
        "subject mismatch is rejected",
    )?;
    Ok(())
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
        &0,
        "synthetic duplicate quantity contributes no savings",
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
        &duplicate_assessment.pricing,
        &Pricing::Unpriced(UnpricedReason::MissingQuantityEvidence),
        "duplicate evidence has no independently evidenced billable quantity",
    )?;
    require_eq(
        &duplicate_assessment.decision,
        &Decision::NotAssessed,
        "duplicate decision",
    )?;
    require_eq(&duplicate_item.amount_minor(), &None, "duplicate amount")?;
    require(
        duplicate_item.publication().is_none(),
        "duplicate publication",
    )?;
    require_eq(
        &duplicate_assessment.remediation(),
        &None,
        "duplicate remediation requires pair-level quantity evidence",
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
        &valid_assessment.pricing,
        &Pricing::Unpriced(UnpricedReason::MissingQuantityEvidence),
        "duplicate evidence has no independently evidenced billable quantity",
    )?;
    require_eq(
        &valid_assessment.decision,
        &Decision::NotAssessed,
        "valid decision",
    )?;
    require(
        valid_item.publication().is_none(),
        "unpriced duplicate publication",
    )?;

    let mut missing_quantity = valid;
    let mut signal = missing_quantity.signal.ok_or("missing quantity signal")?;
    signal.billable_quantity_scaled = None;
    missing_quantity.signal = Some(signal);
    let missing_quantity_report = assess(&[missing_quantity], &index)?;
    require_eq(
        &missing_quantity_report.recommended_savings_minor,
        &0,
        "missing quantity savings",
    )?;
    let missing_quantity_item = only_item(&missing_quantity_report)?;
    match missing_quantity_item {
        Item::Unknown { reason, .. } => require_eq(
            reason,
            &NotAssessedReason::MissingQuantity,
            "missing quantity reason",
        )?,
        other => {
            return Err(format!("expected missing quantity to be unknown, got {other:?}").into());
        }
    }
    require(
        missing_quantity_item.publication().is_none(),
        "missing quantity publication",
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
        only_item(&recovered_report)?.publication().is_none(),
        "unpriced recovery has no publication",
    )?;
    Ok(())
}

#[test]
fn public_listener_consumer_does_not_reuse_or_publish_adverse_state() -> TestResult {
    let index = offer_index()?;
    let valid = observation(CheckId::UnreferencedSharedListener, 92)?;
    let valid_report = assess(&[valid], &index)?;
    let repeated_report = assess(&[valid], &index)?;
    require_eq(&repeated_report, &valid_report, "listener repeat result")?;
    require_eq(
        &valid_report.recommended_savings_minor,
        &0,
        "listener savings",
    )?;

    let valid_item = only_item(&valid_report)?;
    let valid_assessment = assessed(valid_item)?;
    require_eq(
        &valid_assessment.id,
        &CheckId::UnreferencedSharedListener,
        "listener ID",
    )?;
    require_eq(&valid_assessment.subject, &92, "listener subject")?;
    require_eq(&valid_assessment.evidence, &valid, "listener evidence")?;
    require_eq(
        &valid_assessment.pricing,
        &Pricing::Unpriced(UnpricedReason::NoAvoidableCharge),
        "listener price reason",
    )?;
    require_eq(
        &valid_assessment.decision,
        &Decision::NotAssessed,
        "listener decision",
    )?;
    require(valid_item.publication().is_none(), "listener publication")?;

    let mut missing_source = valid;
    missing_source.source = None;
    let adverse_report = assess(&[missing_source], &index)?;
    require_eq(
        &adverse_report.recommended_savings_minor,
        &0,
        "listener adverse savings",
    )?;
    match only_item(&adverse_report)? {
        Item::Unknown {
            id,
            subject,
            reason,
            ..
        } => {
            require_eq(
                id,
                &CheckId::UnreferencedSharedListener,
                "adverse listener ID",
            )?;
            require_eq(subject, &92, "adverse listener subject")?;
            require_eq(
                reason,
                &NotAssessedReason::MissingSource,
                "adverse listener reason",
            )?;
        }
        other => return Err(format!("expected unknown listener, got {other:?}").into()),
    }
    let adverse_item = only_item(&adverse_report)?;
    require_eq(
        &adverse_item.amount_minor(),
        &None,
        "adverse listener amount",
    )?;
    require(
        adverse_item.publication().is_none(),
        "adverse listener publication",
    )?;

    let mut active = valid;
    let mut signal = active.signal.ok_or("missing listener signal")?;
    signal.active_counterexample = true;
    active.signal = Some(signal);
    let active_report = assess(&[active], &index)?;
    require(
        active_report.items.is_empty(),
        "active listener must not match",
    )?;
    require_eq(
        &active_report.recommended_savings_minor,
        &0,
        "active listener savings",
    )?;

    let recovered_report = assess(&[valid], &index)?;
    require_eq(&recovered_report, &valid_report, "listener recovery")?;
    require(
        only_item(&recovered_report)?.publication().is_none(),
        "listener recovery stays unpriced",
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
        &0,
        "exact duplicate threshold has no independent quantity",
    )?;
    let exact_item = only_item(&exact_report)?;
    require_eq(
        &exact_item.id(),
        &CheckId::DuplicateOverlappingLoadBalancer,
        "exact duplicate ID",
    )?;
    require_eq(
        &exact_item.amount_minor(),
        &None,
        "exact duplicate remains unpriced without independent quantity",
    )?;
    require(
        exact_item.publication().is_none(),
        "exact duplicate cannot be published without independent quantity",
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
        &0,
        "duplicate evidence savings",
    )?;
    let duplicate_item = only_item(&duplicate_report)?;
    require_eq(
        &duplicate_item.id(),
        &CheckId::DuplicateOverlappingLoadBalancer,
        "duplicate evidence ID",
    )?;
    require_eq(
        &duplicate_item.amount_minor(),
        &None,
        "duplicate evidence cannot invent a priced quantity",
    )?;
    require(
        duplicate_item.publication().is_none(),
        "duplicate evidence cannot publish",
    )?;
    Ok(())
}

#[test]
fn public_exclusions_block_guidance_and_publication_without_quantity() -> TestResult {
    let index = offer_index()?;
    let duplicate = observation(CheckId::DuplicateOverlappingLoadBalancer, 111)?;
    for protection in [Protection::Protected, Protection::RetentionLocked] {
        let mut evidence = duplicate;
        evidence.protection = protection;
        let report = assess(&[evidence], &index)?;
        let item = only_item(&report)?;
        let assessment = assessed(item)?;
        require_eq(
            &assessment.decision,
            &Decision::NotAssessed,
            "unpriced exclusion decision",
        )?;
        require_eq(
            &assessment.pricing,
            &Pricing::Unpriced(UnpricedReason::MissingQuantityEvidence),
            "exclusion keeps the missing quantity reason",
        )?;
        require_eq(&assessment.remediation(), &None, "exclusion remediation")?;
        require_eq(&item.amount_minor(), &None, "exclusion price")?;
        require_eq(
            &assessment.pricing,
            &Pricing::Unpriced(UnpricedReason::MissingQuantityEvidence),
            "protected duplicate remains unpriced without independent quantity",
        )?;
        require_eq(&report.recommended_savings_minor, &0, "exclusion savings")?;
        require(item.publication().is_none(), "exclusion publication")?;
    }
    Ok(())
}
