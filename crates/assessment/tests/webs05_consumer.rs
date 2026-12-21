//! Consumer-level coverage for the two webs05 EBS policies. Observations go
//! through the public pure assessment adapter, then the existing finding view,
//! current recommendation and CSV encoder. Expected amounts are calculated
//! independently from the fixture quantity and rate, never from a success
//! output constructed by the classifier.

use std::error::Error;

use proptest::prelude::*;
use proptest::test_runner::{Config as ProptestConfig, RngSeed};

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use inventory_assessment::evidence::view::{
    AssessmentView, FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator,
    ScopeDenominator, SectionInput, SectionStatus, ViewBuilder,
};
use inventory_assessment::prices::p01::Currency;
use inventory_assessment::prices::p02::{PriceInstant, ingest_offer_file};
use inventory_assessment::prices::rate::{RateQuery, resolve_rate};
use inventory_assessment::report::csv::savings::{BillingPeriod, SAVINGS_CSV_HEADER};
use inventory_assessment::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
use inventory_assessment::waste::webs05::savings;
use inventory_assessment::waste::webs05::savings::{
    Assessment, AssessmentError, Observation, ProjectionError, assess_observations,
};
use inventory_assessment::waste::webs05::{
    CheckId, ClaimState, Component, Evidence, Exclusion, InstanceState, MonthlyRateEvidence,
    Outcome, ResourceKind, Unknown, Unpriced, VolumeApiName,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_fleet_core::Partition;

const STOPPED: CheckId = CheckId::StoppedInstanceRetention;
const UNCLAIMED: CheckId = CheckId::UnclaimedKubernetesDisk;
const RULE_VERSION: &[u8] = b"1";
const PERIOD: u64 = 90;
const OBSERVED_AT_MS: u64 = 1_735_689_600_000;
const PROVISIONED_GIB: i128 = 40;
const RATE_MICROS: i128 = 8_000;
const EXPECTED_MICROS: i128 = PROVISIONED_GIB * RATE_MICROS;
const EXPECTED_MICROS_U64: u64 = 320_000;
const EXPECTED_AMOUNT: &str = "0.320000";
const EXPECTED_ROW: &str = "123456789012,0.320000,USD,monthly,known\r\n";
const SOURCE: &[u8] = b"cur://webs05-consumer";
macro_rules! try_case {
    ($result:expr) => {
        $result?
    };
}
macro_rules! try_evidence {
    ($result:expr) => {
        match $result {
            Ok(value) => value,
            Err(error) => panic!("test fixture construction failed: {error}"),
        }
    };
}

#[derive(Clone)]
struct Case {
    check: CheckId,
    subject: &'static [u8],
    resource: ResourceKey,
    threshold: i128,
    window: i128,
    valid: Evidence,
    active: Evidence,
}

fn monthly_rate(currency: Currency) -> Result<MonthlyRateEvidence, Box<dyn Error>> {
    rate_for_usage_type(currency, Some("EBS:VolumeUsage.gp3"))
        .ok_or_else(|| "fixture rate has an invalid EBS capacity meter".into())
}

fn rate_for_usage_type(
    currency: Currency,
    usage_type: Option<&str>,
) -> Option<MonthlyRateEvidence> {
    let region = Region::parse("us-east-1").ok()?;
    let mut offer = serde_json::json!({
        "formatVersion": "v1.0",
        "publicationDate": "2026-01-15T00:00:00Z",
        "products": {"WEB-S05": {"sku": "WEB-S05", "productFamily": "Storage", "attributes": {"regionCode": "us-east-1", "servicecode": "AmazonEC2", "volumeApiName": "gp3"}}},
        "terms": {"OnDemand": {"WEB-S05": {"WEB-S05.TERM": {
            "sku": "WEB-S05",
            "offerTermCode": "TERM",
            "effectiveDate": "2025-01-01T00:00:00Z",
            "termAttributes": {},
            "priceDimensions": {"WEB-S05.TERM.RATE": {
                "rateCode": "WEB-S05.TERM.RATE",
                "description": "monthly storage rate fixture",
                "unit": "GB-Mo",
                "beginRange": "0",
                "endRange": "Inf",
                "appliesTo": [],
                "pricePerUnit": {"USD": "0.008", "EUR": "8.000"}
            }}
        }}}}
    });
    if let Some(usage_type) = usage_type {
        let products = offer.get_mut("products")?.as_object_mut()?;
        let product = products.get_mut("WEB-S05")?.as_object_mut()?;
        let attributes = product.get_mut("attributes")?.as_object_mut()?;
        attributes.insert("usagetype".to_owned(), serde_json::json!(usage_type));
    }
    let bytes = serde_json::to_vec(&offer).ok()?;
    let index = ingest_offer_file(Partition::Aws, region.clone(), &bytes).ok()?;
    let at = PriceInstant::parse("2025-06-01T00:00:00Z").ok()?;
    let resolved = resolve_rate(
        &index,
        RateQuery {
            region: &region,
            sku: "WEB-S05",
            dimensions: &[("regionCode", "us-east-1")],
            term_type: "OnDemand",
            dimension_code: "WEB-S05.TERM.RATE",
            currency,
            at,
            tier: 0,
        },
    )
    .ok()?;
    MonthlyRateEvidence::from_resolved(resolved, &region, at, "WEB-S05", VolumeApiName::Gp3)
}

fn evidence(
    instance_state: Option<InstanceState>,
    claim_state: Option<ClaimState>,
    observed_days: i128,
    window_days: i128,
) -> Result<Evidence, Box<dyn Error>> {
    Ok(Evidence {
        resource_kind: ResourceKind::EbsVolume,
        volume_api_name: Some(VolumeApiName::Gp3),
        instance_state,
        claim_state,
        observation_window_days: Some(window_days),
        observed_days: Some(observed_days),
        dependency_scope_complete: Some(true),
        protected: false,
        retained: false,
        provisioned_gib: Some(PROVISIONED_GIB),
        priced_gib: Some(PROVISIONED_GIB),
        monthly_rate: Some(monthly_rate(Currency::USD)?),
        price_scope_complete: true,
    })
}

fn cases() -> Result<[Case; 2], Box<dyn Error>> {
    let stopped = evidence(Some(InstanceState::Stopped), None, 30, 90)?;
    let mut stopped_active = stopped;
    stopped_active.instance_state = Some(InstanceState::Running);
    let unclaimed = evidence(None, Some(ClaimState::Released), 14, 30)?;
    let mut unclaimed_active = unclaimed;
    unclaimed_active.claim_state = Some(ClaimState::Bound);
    Ok([
        Case {
            check: STOPPED,
            subject: b"vol-0web05stopped",
            resource: volume_key(b"vol-0web05stopped")?,
            threshold: 30,
            window: 90,
            valid: stopped,
            active: stopped_active,
        },
        Case {
            check: UNCLAIMED,
            subject: b"vol-0web05unclaimed",
            resource: volume_key(b"vol-0web05unclaimed")?,
            threshold: 14,
            window: 30,
            valid: unclaimed,
            active: unclaimed_active,
        },
    ])
}

fn sibling(check: CheckId) -> CheckId {
    match check {
        STOPPED => UNCLAIMED,
        UNCLAIMED => STOPPED,
    }
}

fn observation(
    case: &Case,
    check: CheckId,
    evidence: Evidence,
) -> Result<Observation<'static>, Box<dyn Error>> {
    Ok(Observation {
        subject_key: case.subject,
        resource: case.resource.clone(),
        check,
        evidence,
    })
}

fn one(case: &Case, evidence: Evidence) -> Result<Assessment<'static>, Box<dyn Error>> {
    let assessments = assess_observations(&[observation(case, case.check, evidence)?])?;
    assessments
        .into_iter()
        .next()
        .ok_or_else(|| "assessment missing".into())
}

fn one_in_region(
    case: &Case,
    evidence: Evidence,
    region: &str,
) -> Result<Assessment<'static>, Box<dyn Error>> {
    let mut observation = observation(case, case.check, evidence)?;
    observation.resource = volume_key_in_region(case.subject, region)?;
    let assessments = assess_observations(&[observation])?;
    assessments
        .into_iter()
        .next()
        .ok_or_else(|| "assessment missing".into())
}

fn volume_key(subject: &[u8]) -> Result<ResourceKey, Box<dyn Error>> {
    volume_key_in_region(subject, "us-east-1")
}

fn volume_key_in_region(subject: &[u8], region: &str) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse(region)?,
        kind: Kind::parse("AWS::EC2::Volume")?,
        id: ResourceId::parse(std::str::from_utf8(subject)?)?,
    })
}

fn finding_for_resource(
    assessment: &Assessment<'_>,
    usd_micros: u64,
    source: &[u8],
) -> Result<Finding, Box<dyn Error>> {
    finding_with_reference_and_source(assessment, usd_micros, [5; 32], source)
}
fn finding_for(assessment: &Assessment<'_>, usd_micros: u64) -> Result<Finding, Box<dyn Error>> {
    finding_with_reference_and_source(assessment, usd_micros, [5; 32], SOURCE)
}

fn finding_with_reference(
    assessment: &Assessment<'_>,
    usd_micros: u64,
    reference: [u8; 32],
) -> Result<Finding, Box<dyn Error>> {
    finding_with_reference_and_source(assessment, usd_micros, reference, SOURCE)
}

fn finding_with_reference_and_source(
    assessment: &Assessment<'_>,
    usd_micros: u64,
    reference: [u8; 32],
    source: &[u8],
) -> Result<Finding, Box<dyn Error>> {
    let mut scope = Vec::new();
    scope.try_reserve_exact(4 + assessment.resource.account.as_str().len())?;
    scope.extend_from_slice(b"aws/");
    scope.extend_from_slice(assessment.resource.account.as_str().as_bytes());
    let envelope = Envelope::new(
        EvidenceContext::known(Eligibility::Eligible, &scope)?,
        CoverageClass::Fresh,
        ReasonCode::None,
        OBSERVED_AT_MS,
        1000,
        AmountBasis::Gross { usd_micros },
    )?;
    Ok(Finding::new(
        assessment.rule_id().as_bytes(),
        RULE_VERSION,
        assessment.subject_key,
        source,
        EvidenceReference::from_bytes(reference),
        PERIOD,
        envelope,
    )?)
}

fn view_for<'a>(
    assessment: &Assessment<'_>,
    finding: &'a Finding,
    key: &'a ResourceKey,
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    view_for_findings(assessment, &[finding], key)
}

fn view_for_findings<'a>(
    assessment: &Assessment<'_>,
    findings: &[&'a Finding],
    key: &'a ResourceKey,
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let coverage = [ResourceCoverageEvidence::new(
        key,
        Eligibility::Eligible,
        true,
        SOURCE,
    )];
    let status = match assessment.outcome {
        Outcome::NotAssessed(_) => SectionStatus::Partial,
        Outcome::Match { .. } | Outcome::NoMatch(_) => SectionStatus::Complete,
    };
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "webs05-consumer",
        status,
        findings,
        eligible_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &coverage,
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links: &[(key, SOURCE)],
        scope_explanations: &[],
        observed_at_ms: OBSERVED_AT_MS,
    })?;
    Ok(builder.finish())
}

fn safe_report<'view, 'data>(
    view: &'view AssessmentView<'data>,
) -> Result<ShareSafeReport<'data>, Box<dyn Error>> {
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
    share_view(view, &policy).map_err(Into::into)
}

fn view_for_batch<'a>(
    findings: &[&'a Finding],
    keys: &[ResourceKey],
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let sources: Vec<_> = findings
        .iter()
        .map(|finding| finding.evidence_source())
        .collect();
    let coverage: Vec<_> = keys
        .iter()
        .zip(&sources)
        .map(|(key, source)| {
            ResourceCoverageEvidence::new(key, Eligibility::Eligible, true, source)
        })
        .collect();
    let source_links: Vec<_> = keys
        .iter()
        .zip(&sources)
        .map(|(key, source)| (key, *source))
        .collect();
    let finding_resources: Vec<_> = findings
        .iter()
        .zip(keys)
        .map(|(finding, key)| FindingResourceBinding::new(finding, key))
        .collect();
    let mut builder = ViewBuilder::new();
    builder.add_section_with_finding_resources(
        SectionInput {
            id: "webs05-consumer",
            status: SectionStatus::Complete,
            findings,
            eligible_resources: ResourceDenominator::Known {
                eligible: u32::try_from(keys.len())?,
                observed: u32::try_from(keys.len())?,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &coverage,
            expected_scopes: ScopeDenominator::Known { expected: 0 },
            scope_outcomes: &[],
            source_links: &source_links,
            scope_explanations: &[],
            observed_at_ms: OBSERVED_AT_MS,
        },
        &finding_resources,
    )?;
    Ok(builder.finish())
}

fn project(
    assessment: &Assessment<'_>,
    view: &AssessmentView<'_>,
) -> Result<String, Box<dyn Error>> {
    project_as_currency(assessment, view, "USD")
}

fn project_as_currency(
    assessment: &Assessment<'_>,
    view: &AssessmentView<'_>,
    currency: &str,
) -> Result<String, Box<dyn Error>> {
    project_with_terms(assessment, view, currency, BillingPeriod::Monthly)
}

fn project_with_terms(
    assessment: &Assessment<'_>,
    view: &AssessmentView<'_>,
    currency: &str,
    billing_period: BillingPeriod,
) -> Result<String, Box<dyn Error>> {
    let safe = safe_report(view)?;
    Ok(savings::project_assessment_csv(
        assessment,
        view,
        &safe,
        "webs05-consumer",
        RULE_VERSION,
        PERIOD,
        currency,
        billing_period,
    )?)
}

fn publish(assessment: &Assessment<'_>) -> Result<String, Box<dyn Error>> {
    let finding = finding_for(assessment, EXPECTED_MICROS_U64)?;
    let view = view_for(assessment, &finding, &assessment.resource)?;
    let safe = safe_report(&view)?;
    let observation = Observation {
        subject_key: assessment.subject_key,
        resource: assessment.resource.clone(),
        check: assessment.check,
        evidence: assessment.evidence,
    };
    Ok(savings::project_observations_csv(
        &[observation],
        &view,
        &safe,
        "webs05-consumer",
        RULE_VERSION,
        PERIOD,
        "USD",
        BillingPeriod::Monthly,
    )?)
}

fn assert_priced(assessment: &Assessment<'_>) {
    assert!(matches!(
        assessment.outcome,
        Outcome::Match {
            check,
            observed_days,
            component: Component::Priced { monthly_micros: EXPECTED_MICROS },
        } if check == assessment.check && Some(observed_days) == assessment.evidence.observed_days
    ));
    assert!(assessment.remediation().is_some());
}

fn assert_header_only(csv: &str) {
    assert_eq!(csv, SAVINGS_CSV_HEADER);
    assert!(!csv.contains(EXPECTED_AMOUNT));
    assert!(!csv.contains(",0,"));
}

#[test]
fn unbound_claim_is_priced_through_public_assessment_and_csv() -> Result<(), Box<dyn Error>> {
    let mut case = cases()?
        .into_iter()
        .nth(1)
        .ok_or("unclaimed case missing")?;
    case.valid.claim_state = Some(ClaimState::Unbound);

    let assessment = one(&case, case.valid)?;
    assert!(matches!(
        assessment.outcome,
        Outcome::Match {
            check: UNCLAIMED,
            component: Component::Priced {
                monthly_micros: EXPECTED_MICROS
            },
            ..
        }
    ));
    assert_eq!(
        publish(&assessment)?,
        format!("{SAVINGS_CSV_HEADER}{EXPECTED_ROW}")
    );
    Ok(())
}

#[test]
fn rate_from_another_region_cannot_be_priced_or_published() -> Result<(), Box<dyn Error>> {
    let case = cases()?.into_iter().next().ok_or("stopped case missing")?;

    let assessment = one_in_region(&case, case.valid, "us-west-2")?;
    assert_eq!(
        assessment.outcome,
        Outcome::NotAssessed(Unknown::PriceRegionMismatch)
    );
    assert_header_only(&publish(&assessment)?);
    Ok(())
}

#[test]
fn non_ebs_resource_kind_cannot_publish_after_a_valid_assessment() -> Result<(), Box<dyn Error>> {
    let case = cases()?.into_iter().next().ok_or("stopped case missing")?;
    let accepted = one(&case, case.valid)?;
    assert_eq!(
        publish(&accepted)?,
        format!("{SAVINGS_CSV_HEADER}{EXPECTED_ROW}")
    );

    let mut wrong_kind = observation(&case, case.check, case.valid)?;
    wrong_kind.resource.kind = Kind::parse("AWS::RDS::DBInstance")?;
    let rejected = assess_observations(&[wrong_kind])?
        .into_iter()
        .next()
        .ok_or("wrong-kind assessment missing")?;
    assert_eq!(rejected.resource.kind.as_str(), "AWS::RDS::DBInstance");
    assert_eq!(rejected.outcome, Outcome::NoMatch(Exclusion::WrongKind));
    assert_eq!(rejected.remediation(), None);
    assert_header_only(&publish(&rejected)?);
    Ok(())
}

#[test]
fn unclaimed_gp2_volume_with_gp3_rate_is_unpriced_at_public_boundary() -> Result<(), Box<dyn Error>>
{
    let case = cases()?
        .into_iter()
        .nth(1)
        .ok_or("unclaimed case missing")?;
    let accepted = one(&case, case.valid)?;
    assert_eq!(
        publish(&accepted)?,
        format!("{SAVINGS_CSV_HEADER}{EXPECTED_ROW}")
    );

    let mut mismatched_volume = case.valid;
    mismatched_volume.volume_api_name = Some(VolumeApiName::Gp2);
    let rejected = one(&case, mismatched_volume)?;
    assert_eq!(rejected.resource.kind.as_str(), "AWS::EC2::Volume");
    assert!(matches!(
        rejected.outcome,
        Outcome::Match {
            check: UNCLAIMED,
            component: Component::Unpriced(Unpriced::MissingRate),
            ..
        }
    ));
    assert_header_only(&publish(&rejected)?);
    Ok(())
}

#[test]
fn capacity_meter_rejection_is_publicly_unpriced() -> Result<(), Box<dyn Error>> {
    assert!(rate_for_usage_type(Currency::USD, None).is_none());
    assert!(rate_for_usage_type(Currency::USD, Some("EBS:VolumeUsage.gp2")).is_none());
    assert!(rate_for_usage_type(Currency::USD, Some("EBS:VolumeUsage.gp3-extra")).is_none());

    let case = cases().into_iter().next().ok_or("case missing")?;
    let mut missing = case.valid;
    missing.volume_api_name = None;
    let assessed = one(&case, missing)?;
    assert!(matches!(
        assessed.outcome,
        Outcome::Match {
            component: Component::Unpriced(Unpriced::MissingRate),
            ..
        }
    ));
    assert_header_only(&publish(&assessed)?);

    let mut wrong_meter = case.valid;
    wrong_meter.volume_api_name = Some(VolumeApiName::Gp2);
    let assessed = one(&case, wrong_meter)?;
    assert!(matches!(
        assessed.outcome,
        Outcome::Match {
            component: Component::Unpriced(Unpriced::MissingRate),
            ..
        }
    ));
    assert_header_only(&publish(&assessed)?);
    Ok(())
}

#[test]
fn same_volume_storage_savings_are_credited_once_in_both_orders() -> Result<(), Box<dyn Error>> {
    let subject = b"vol-0web05shared";
    let shared_evidence = try_case!(evidence(
        Some(InstanceState::Stopped),
        Some(ClaimState::Released),
        30,
        90,
    ));
    let resource = volume_key(subject)?;
    let observations = [
        Observation {
            subject_key: subject,
            resource: resource.clone(),
            check: STOPPED,
            evidence: shared_evidence,
        },
        Observation {
            subject_key: subject,
            resource,
            check: UNCLAIMED,
            evidence: shared_evidence,
        },
    ];
    let [first_observation, second_observation] = observations;
    for ordered in [
        [first_observation.clone(), second_observation.clone()],
        [second_observation, first_observation],
    ] {
        let assessments = assess_observations(&ordered)?;
        assert_eq!(assessments.len(), 2);
        for assessment in &assessments {
            assert_priced(assessment);
        }

        let first = assessments.first().ok_or("first assessment missing")?;
        let second = assessments.get(1).ok_or("second assessment missing")?;
        let micros = EXPECTED_MICROS_U64;
        let findings = [
            finding_for_resource(first, micros, b"inventory://shared")?,
            finding_for_resource(second, micros, b"inventory://shared")?,
        ];
        let [first_finding, second_finding] = findings;
        let references = [first_finding, second_finding];
        let keys = [first.resource.clone(), second.resource.clone()];
        let view = view_for_batch(&references, &keys)?;
        let safe = safe_report(&view)?;
        let csv = savings::project_observations_csv(
            &ordered,
            &view,
            &safe,
            "webs05-consumer",
            RULE_VERSION,
            PERIOD,
            "USD",
            BillingPeriod::Monthly,
        )?;
        assert_eq!(csv, format!("{SAVINGS_CSV_HEADER}{EXPECTED_ROW}"));
    }
    Ok(())
}

#[test]
fn scoped_resource_identity_separates_shared_local_ids_across_regions() -> Result<(), Box<dyn Error>>
{
    let subject = b"vol-0web05regional";
    let first_resource = volume_key_in_region(subject, "us-east-1")?;
    let second_resource = volume_key_in_region(subject, "us-west-2")?;
    let mut first_evidence = try_case!(evidence(Some(InstanceState::Stopped), None, 30, 90,));
    first_evidence.provisioned_gib = Some(40);
    first_evidence.priced_gib = Some(40);
    let first = Observation {
        subject_key: subject,
        resource: first_resource.clone(),
        check: STOPPED,
        evidence: first_evidence,
    };
    let same_evidence_in_other_scope = Observation {
        subject_key: subject,
        resource: second_resource.clone(),
        check: STOPPED,
        evidence: first_evidence,
    };
    let same_evidence_scopes = [first.clone(), same_evidence_in_other_scope];
    let same_evidence_assessments = assess_observations(&same_evidence_scopes)?;
    assert_eq!(same_evidence_assessments.len(), 2);
    assert_eq!(
        same_evidence_assessments[0].evidence,
        same_evidence_assessments[1].evidence
    );
    assert_eq!(
        same_evidence_assessments[0].check,
        same_evidence_assessments[1].check
    );
    assert_ne!(
        same_evidence_assessments[0].resource,
        same_evidence_assessments[1].resource
    );
    let same_evidence_findings = [
        finding_for_resource(
            &same_evidence_assessments[0],
            320_000,
            b"inventory://east-same",
        )?,
        finding_for_resource(
            &same_evidence_assessments[1],
            320_000,
            b"inventory://west-same",
        )?,
    ];
    let same_evidence_refs = [&same_evidence_findings[0], &same_evidence_findings[1]];
    let same_evidence_keys = [first_resource.clone(), second_resource.clone()];
    let same_evidence_view = view_for_batch(&same_evidence_refs, &same_evidence_keys)?;
    let same_evidence_safe = safe_report(&same_evidence_view)?;
    let same_evidence_csv = savings::project_observations_csv(
        &same_evidence_scopes,
        &same_evidence_view,
        &same_evidence_safe,
        "webs05-consumer",
        RULE_VERSION,
        PERIOD,
        "USD",
        BillingPeriod::Monthly,
    )?;
    assert_eq!(same_evidence_csv.matches(SAVINGS_CSV_HEADER).count(), 1);
    assert_eq!(same_evidence_csv.matches(EXPECTED_ROW).count(), 2);
    let mut second_evidence = first_evidence;
    second_evidence.provisioned_gib = Some(80);
    second_evidence.priced_gib = Some(80);
    let second = Observation {
        subject_key: subject,
        resource: second_resource.clone(),
        check: STOPPED,
        evidence: second_evidence,
    };
    let replay = [first.clone(), second.clone(), first.clone()];
    let assessments = assess_observations(&replay)?;
    assert_eq!(assessments.len(), 2);
    assert_eq!(assessments[0].resource, first_resource);
    assert_eq!(assessments[1].resource, second_resource);
    assert_eq!(assessments[0].evidence, first.evidence);
    assert_eq!(assessments[1].evidence, second.evidence);
    let first_finding = finding_for_resource(&assessments[0], 320_000, b"inventory://east")?;
    let second_finding = finding_for_resource(&assessments[1], 640_000, b"inventory://west")?;
    let second_policy_same_evidence = Observation {
        subject_key: subject,
        resource: first_resource.clone(),
        check: UNCLAIMED,
        evidence: first_evidence,
    };
    let alternate_policy = [first.clone(), second_policy_same_evidence];
    let alternate_policy_order = [alternate_policy[1].clone(), alternate_policy[0].clone()];
    let alternate_policy_reverse_assessments = assess_observations(&alternate_policy_order)?;
    assert_eq!(alternate_policy_reverse_assessments.len(), 2);
    assert_eq!(
        alternate_policy_reverse_assessments[0].resource,
        alternate_policy_reverse_assessments[1].resource
    );
    assert_ne!(
        alternate_policy_reverse_assessments[0].check,
        alternate_policy_reverse_assessments[1].check
    );
    let alternate_policy_assessments = assess_observations(&alternate_policy)?;
    assert_eq!(alternate_policy_assessments.len(), 2);
    assert_eq!(
        alternate_policy_assessments[0].evidence,
        alternate_policy_assessments[1].evidence
    );
    assert_eq!(
        alternate_policy_assessments[0].resource,
        alternate_policy_assessments[1].resource
    );
    assert_ne!(
        alternate_policy_assessments[0].check,
        alternate_policy_assessments[1].check
    );
    let findings = [&first_finding, &second_finding];
    let keys = [first_resource.clone(), second_resource.clone()];
    let view = view_for_batch(&findings, &keys)?;
    let safe = safe_report(&view)?;
    let project_batch = |observations: &[Observation<'_>]| {
        savings::project_observations_csv(
            observations,
            &view,
            &safe,
            "webs05-consumer",
            RULE_VERSION,
            PERIOD,
            "USD",
            BillingPeriod::Monthly,
        )
    };
    let csv = project_batch(&replay)?;
    assert_eq!(
        csv.matches("123456789012,0.320000,USD,monthly,known\r\n")
            .count(),
        1
    );
    assert_eq!(
        csv.matches("123456789012,0.640000,USD,monthly,known\r\n")
            .count(),
        1
    );

    let mut changed = first_evidence;
    changed.provisioned_gib = Some(41);
    changed.priced_gib = Some(41);
    let conflict = Observation {
        evidence: changed,
        ..first.clone()
    };
    for ordered in [
        [first.clone(), conflict.clone()],
        [conflict.clone(), first.clone()],
    ] {
        assert_eq!(
            assess_observations(&ordered),
            Err(AssessmentError::ConflictingEvidence)
        );
    }

    let mut adverse = first_evidence;
    adverse.instance_state = Some(InstanceState::Running);
    let adverse_observation = Observation {
        evidence: adverse,
        ..first.clone()
    };
    let adverse_batch = [adverse_observation, second.clone()];
    assert_eq!(
        project_batch(&adverse_batch)?
            .matches("123456789012,")
            .count(),
        1
    );
    let mut changed_repriced = changed;
    changed_repriced.provisioned_gib = Some(40);
    changed_repriced.priced_gib = Some(40);
    let recovery = Observation {
        evidence: changed_repriced,
        ..first.clone()
    };
    assert_eq!(
        project_batch(&[recovery, second.clone()])?
            .matches("123456789012,")
            .count(),
        2
    );
    assert_eq!(project_batch(&replay)?.matches("123456789012,").count(), 2);
    Ok(())
}

#[test]
fn same_capacity_on_distinct_volumes_is_credited_for_each() -> Result<(), Box<dyn Error>> {
    let first_subject = b"vol-0web05first";
    let second_subject = b"vol-0web05second";
    let first_evidence = try_case!(evidence(
        Some(InstanceState::Stopped),
        Some(ClaimState::Released),
        30,
        90,
    ));
    let second_evidence = try_case!(evidence(Some(InstanceState::Stopped), None, 30, 90));
    let observations = [
        Observation {
            subject_key: first_subject,
            resource: volume_key(first_subject)?,
            check: STOPPED,
            evidence: first_evidence,
        },
        Observation {
            subject_key: first_subject,
            resource: volume_key(first_subject)?,
            check: UNCLAIMED,
            evidence: first_evidence,
        },
        Observation {
            subject_key: second_subject,
            resource: volume_key(second_subject)?,
            check: STOPPED,
            evidence: second_evidence,
        },
    ];
    let assessments = assess_observations(&observations)?;
    assert_eq!(assessments.len(), 3);
    for assessment in &assessments {
        assert_priced(assessment);
    }
    let first = assessments.first().ok_or("first assessment missing")?;
    let second = assessments.get(1).ok_or("second assessment missing")?;
    let third = assessments.get(2).ok_or("third assessment missing")?;
    let micros = EXPECTED_MICROS_U64;
    let findings = [
        finding_for(first, micros)?,
        finding_for(second, micros)?,
        finding_for(third, micros)?,
    ];
    let [first_finding, second_finding, third_finding] = findings;
    let finding_refs = [first_finding, second_finding, third_finding];
    let keys = [
        first.resource.clone(),
        second.resource.clone(),
        third.resource.clone(),
    ];
    let view = view_for_batch(&finding_refs, &keys)?;
    let safe = safe_report(&view)?;
    let csv = savings::project_observations_csv(
        &observations,
        &view,
        &safe,
        "webs05-consumer",
        RULE_VERSION,
        PERIOD,
        "USD",
        BillingPeriod::Monthly,
    )?;
    assert_eq!(
        csv,
        format!("{SAVINGS_CSV_HEADER}{EXPECTED_ROW}{EXPECTED_ROW}"),
    );
    Ok(())
}

#[test]
fn unclaimed_credit_is_suppressed_only_when_stopped_finding_matches_assessment()
-> Result<(), Box<dyn Error>> {
    let subject = b"vol-0web05mispriced";
    let mut stopped = try_case!(evidence(
        Some(InstanceState::Stopped),
        Some(ClaimState::Released),
        40,
        90,
    ));
    stopped.provisioned_gib = Some(40);
    stopped.priced_gib = Some(40);
    let unclaimed = stopped;
    let observations = [
        Observation {
            subject_key: subject,
            resource: volume_key(subject)?,
            check: STOPPED,
            evidence: stopped,
        },
        Observation {
            subject_key: subject,
            resource: volume_key(subject)?,
            check: UNCLAIMED,
            evidence: unclaimed,
        },
    ];
    let assessments = assess_observations(&observations)?;
    assert_eq!(assessments.len(), 2);
    let stopped_assessment = assessments
        .iter()
        .find(|assessment| assessment.check == STOPPED)
        .ok_or("stopped assessment missing")?;
    let unclaimed_assessment = assessments
        .iter()
        .find(|assessment| assessment.check == UNCLAIMED)
        .ok_or("unclaimed assessment missing")?;
    let stopped_finding = finding_for(stopped_assessment, 320_000)?;
    let unclaimed_finding = finding_for(unclaimed_assessment, 320_000)?;
    let findings = [&stopped_finding, &unclaimed_finding];
    let key = volume_key(subject)?;
    let keys = [key];
    let view = view_for_batch(&findings, &keys)?;
    let safe = safe_report(&view)?;

    let batch_csv = savings::project_observations_csv(
        &observations,
        &view,
        &safe,
        "webs05-consumer",
        RULE_VERSION,
        PERIOD,
        "USD",
        BillingPeriod::Monthly,
    )?;
    assert_eq!(batch_csv, format!("{SAVINGS_CSV_HEADER}{EXPECTED_ROW}"));

    let standalone_csv = savings::project_assessment_csv(
        unclaimed_assessment,
        &view,
        &safe,
        "webs05-consumer",
        RULE_VERSION,
        PERIOD,
        "USD",
        BillingPeriod::Monthly,
    )?;
    assert_eq!(
        standalone_csv,
        format!("{SAVINGS_CSV_HEADER}{EXPECTED_ROW}")
    );
    Ok(())
}

#[test]
fn stopped_capacity_is_canonical_when_same_subject_observations_disagree()
-> Result<(), Box<dyn Error>> {
    let subject = b"vol-0web05mismatch";
    let mut stopped_evidence = try_case!(evidence(
        Some(InstanceState::Stopped),
        Some(ClaimState::Released),
        40,
        90,
    ));
    stopped_evidence.provisioned_gib = Some(40);
    stopped_evidence.priced_gib = Some(40);
    let mut unclaimed_evidence = stopped_evidence;
    unclaimed_evidence.provisioned_gib = Some(80);
    unclaimed_evidence.priced_gib = Some(80);
    let observations = [
        Observation {
            subject_key: subject,
            resource: volume_key(subject)?,
            check: STOPPED,
            evidence: stopped_evidence,
        },
        Observation {
            subject_key: subject,
            resource: volume_key(subject)?,
            check: UNCLAIMED,
            evidence: unclaimed_evidence,
        },
    ];
    let expected_row = "123456789012,0.320000,USD,monthly,known\r\n";
    let expected_unclaimed_row = "123456789012,0.640000,USD,monthly,known\r\n";

    let [first_observation, second_observation] = observations;
    for ordered in [
        [first_observation.clone(), second_observation.clone()],
        [second_observation, first_observation],
    ] {
        let assessments = assess_observations(&ordered)?;
        assert_eq!(assessments.len(), 2);
        let first = assessments.first().ok_or("first assessment missing")?;
        let second = assessments.get(1).ok_or("second assessment missing")?;
        let findings = [
            finding_for_resource(
                first,
                u64::from(if first.check == STOPPED { 320 } else { 640 }) * 1_000,
                b"inventory://mismatch",
            )?,
            finding_for_resource(
                second,
                u64::from(if second.check == STOPPED { 320 } else { 640 }) * 1_000,
                b"inventory://mismatch",
            )?,
        ];
        let [first_finding, second_finding] = findings;
        let finding_refs = [first_finding, second_finding];
        let keys = [first.resource.clone(), second.resource.clone()];
        let view = view_for_batch(&finding_refs, &keys)?;
        let safe = safe_report(&view)?;

        let csv = savings::project_observations_csv(
            &ordered,
            &view,
            &safe,
            "webs05-consumer",
            RULE_VERSION,
            PERIOD,
            "USD",
            BillingPeriod::Monthly,
        )?;
        assert_eq!(csv, format!("{SAVINGS_CSV_HEADER}{expected_row}"));

        // Standalone calls receive one assessment each, not the paired source
        // observations. The unclaimed assessment's 80-GiB evidence implies a
        // 640,000-micro stopped candidate, which does not match the current
        // stopped finding's 320,000-micro basis; do not suppress this genuine
        // mismatch. Only the paired batch can use the actual 40-GiB stopped
        // observation to deduplicate the unclaimed claim.
        for assessment in &assessments {
            let csv = savings::project_assessment_csv(
                assessment,
                &view,
                &safe,
                "webs05-consumer",
                RULE_VERSION,
                PERIOD,
                "USD",
                BillingPeriod::Monthly,
            )?;
            if assessment.check == STOPPED {
                assert_eq!(csv, format!("{SAVINGS_CSV_HEADER}{expected_row}"));
            } else {
                assert_eq!(csv, format!("{SAVINGS_CSV_HEADER}{expected_unclaimed_row}"));
            }
        }
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 32,
        rng_seed: RngSeed::Fixed(0x05EB_5105),
        ..ProptestConfig::default()
    })]

    #[test]
    fn same_resource_monthly_capacity_is_credited_once_for_bounded_valid_evidence(
        observed_days in 0_i128..=90,
        provisioned_gib in 1_i128..=128,
        reverse_order in any::<bool>(),
    ) {
        let subject = b"vol-0web05property";
        let mut shared_evidence = try_case!(evidence(
            Some(InstanceState::Stopped),
            Some(ClaimState::Released),
            observed_days,
            90,
        ));
        shared_evidence.provisioned_gib = Some(provisioned_gib);
        shared_evidence.priced_gib = Some(provisioned_gib);
        let stopped = Observation {
            subject_key: subject,
            resource: try_case!(volume_key(subject)),
            check: STOPPED,
            evidence: shared_evidence,
        };
        let unclaimed = Observation {
            subject_key: subject,
            resource: try_case!(volume_key(subject)),
            check: UNCLAIMED,
            evidence: shared_evidence,
        };
        let observations = if reverse_order {
            [unclaimed, stopped]
        } else {
            [stopped, unclaimed]
        };
        macro_rules! try_case {
            ($result:expr) => {
                $result.map_err(|error| TestCaseError::fail(error.to_string()))?
            };
        }
        let assessments = try_case!(assess_observations(&observations));
        prop_assert_eq!(assessments.len(), 2);
        let first = assessments
            .get(0)
            .ok_or_else(|| TestCaseError::fail("first assessment missing"))?;
        let second = assessments
            .get(1)
            .ok_or_else(|| TestCaseError::fail("second assessment missing"))?;
        let expected_micros = provisioned_gib * RATE_MICROS;
        let expected_amount = format!(
            "{}.{:06}",
            expected_micros / 1_000_000,
            expected_micros % 1_000_000,
        );
        let stopped_expected = if observed_days < 30 {
            Outcome::NoMatch(Exclusion::BelowThreshold)
        } else {
            Outcome::Match {
                check: STOPPED,
                observed_days,
                component: Component::Priced { monthly_micros: expected_micros },
            }
        };
        let unclaimed_expected = if observed_days < 14 {
            Outcome::NoMatch(Exclusion::BelowThreshold)
        } else {
            Outcome::Match {
                check: UNCLAIMED,
                observed_days,
                component: Component::Priced { monthly_micros: expected_micros },
            }
        };
        let stopped = assessments
            .iter()
            .find(|item| item.check == STOPPED)
            .ok_or_else(|| TestCaseError::fail("stopped assessment missing"))?;
        let unclaimed = assessments
            .iter()
            .find(|item| item.check == UNCLAIMED)
            .ok_or_else(|| TestCaseError::fail("unclaimed assessment missing"))?;
        prop_assert_eq!(stopped.outcome, stopped_expected);
        prop_assert_eq!(unclaimed.outcome, unclaimed_expected);

        let expected_micros_u64 = u64::try_from(expected_micros)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let first_finding = try_case!(finding_for(first, expected_micros_u64));
        let second_finding = try_case!(finding_for(second, expected_micros_u64));
        let finding_refs = [&first_finding, &second_finding];
        let keys = [first.resource.clone(), second.resource.clone()];
        let view = try_case!(view_for_batch(&finding_refs, &keys));
        let safe = try_case!(safe_report(&view));
        let csv = try_case!(savings::project_observations_csv(
            &observations,
            &view,
            &safe,
            "webs05-consumer",
            RULE_VERSION,
            PERIOD,
            "USD",
            BillingPeriod::Monthly,
        ));
        let expected_row_count = if observed_days >= 14 { 1 } else { 0 };
        prop_assert_eq!(csv.matches("123456789012,").count(), expected_row_count);
        let expected_csv = if observed_days < 14 {
            SAVINGS_CSV_HEADER.to_owned()
        } else {
            format!(
                "{SAVINGS_CSV_HEADER}123456789012,{expected_amount},USD,monthly,known\r\n"
            )
        };
        prop_assert_eq!(csv, expected_csv);

        // Standalone calls project each assessment independently. Only the
        // paired batch applies the same-resource canonical credit.
        let mut standalone_outputs = Vec::new();
        for assessment in &assessments {
            standalone_outputs.push(try_case!(savings::project_assessment_csv(
                assessment,
                &view,
                &safe,
                "webs05-consumer",
                RULE_VERSION,
                PERIOD,
                "USD",
                BillingPeriod::Monthly,
            )));
        }
        let standalone_rows = standalone_outputs.iter()
            .map(|output| output.matches("123456789012,").count())
            .sum::<usize>();
        let expected_standalone_rows = if observed_days < 14 {
            0
        } else if observed_days < 30 {
            1
        } else {
            2
        };
        prop_assert_eq!(standalone_rows, expected_standalone_rows);
        for (assessment, output) in assessments.iter().zip(&standalone_outputs) {
            let expected = if (assessment.check == UNCLAIMED && observed_days >= 14)
                || (assessment.check == STOPPED && observed_days >= 30)
            {
                expected_csv.as_str()
            } else {
                SAVINGS_CSV_HEADER
            };
            prop_assert_eq!(output.as_str(), expected);
        }
        if observed_days >= 14 {
            let unclaimed = assessments
                .iter()
                .find(|assessment| assessment.check == UNCLAIMED)
                .ok_or_else(|| TestCaseError::fail("unclaimed assessment missing"))?;
            let unclaimed_finding =
                try_case!(finding_for(unclaimed, expected_micros_u64));
            let unclaimed_key = unclaimed.resource.clone();
            let unclaimed_view =
                try_case!(view_for(unclaimed, &unclaimed_finding, &unclaimed_key));
            let unclaimed_safe = try_case!(safe_report(&unclaimed_view));
            let independent_csv = try_case!(savings::project_assessment_csv(
                unclaimed,
                &unclaimed_view,
                &unclaimed_safe,
                "webs05-consumer",
                RULE_VERSION,
                PERIOD,
                "USD",
                BillingPeriod::Monthly,
            ));
            prop_assert_eq!(
                independent_csv,
                format!("{SAVINGS_CSV_HEADER}123456789012,{expected_amount},USD,monthly,known\r\n"),
            );
        }
    }
}

fn valid_examples_are_isolated_and_duplicate_evidence_is_idempotent() -> Result<(), Box<dyn Error>>
{
    for case in try_case!(cases()) {
        let other = sibling(case.check);
        let assessments = assess_observations(&[
            observation(&case, case.check, case.valid)?,
            observation(&case, case.check, case.valid)?,
            observation(&case, other, case.valid)?,
        ])?;
        assert_eq!(assessments.len(), 2, "one item per scoped resource and ID");
        let own = assessments.first().ok_or("own assessment missing")?;
        let other = assessments.get(1).ok_or("other assessment missing")?;
        assert_eq!(own.rule_id(), case.check.as_str());
        assert_eq!(own.evidence, case.valid);
        assert_priced(own);
        assert!(matches!(other.outcome, Outcome::NotAssessed(_)));
        assert_eq!(other.remediation(), None);
        assert_eq!(publish(own)?, format!("{SAVINGS_CSV_HEADER}{EXPECTED_ROW}"));
        assert_header_only(&publish(other)?);
    }
    Ok(())
}

#[test]
fn exact_threshold_either_side_and_duplicates_are_stable() -> Result<(), Box<dyn Error>> {
    for case in try_case!(cases()) {
        for (days, matches) in [
            (case.threshold - 1, false),
            (case.threshold, true),
            (case.threshold + 1, true),
        ] {
            let mut evidence = case.valid;
            evidence.observed_days = Some(days);
            let assessments = assess_observations(&[
                observation(&case, case.check, evidence)?,
                observation(&case, case.check, evidence)?,
            ])?;
            assert_eq!(assessments.len(), 1);
            let assessment = assessments.first().ok_or("assessment missing")?;
            if matches {
                assert_priced(assessment);
                assert_eq!(
                    publish(assessment)?,
                    format!("{SAVINGS_CSV_HEADER}{EXPECTED_ROW}")
                );
            } else {
                assert_eq!(
                    assessment.outcome,
                    Outcome::NoMatch(Exclusion::BelowThreshold)
                );
                assert_eq!(assessment.remediation(), None);
                assert_header_only(&publish(assessment)?);
            }
        }
    }
    Ok(())
}

#[test]
fn adverse_then_recovery_never_republishes_a_stale_amount() -> Result<(), Box<dyn Error>> {
    for case in try_case!(cases()) {
        let mut missing_signal = case.valid;
        match case.check {
            STOPPED => missing_signal.instance_state = None,
            UNCLAIMED => missing_signal.claim_state = None,
        }
        let missing_signal_unknown = match case.check {
            STOPPED => Unknown::MissingInstanceState,
            UNCLAIMED => Unknown::MissingClaimState,
        };
        let mut missing_window = case.valid;
        missing_window.observation_window_days = None;
        let mut missing_observations = case.valid;
        missing_observations.observed_days = None;
        let mut short_window = case.valid;
        short_window.observation_window_days = Some(case.window - 1);
        let eur_currency = Currency::parse("EUR")?;
        let eur_rate = monthly_rate(eur_currency)?;
        let mut mislabeled_rate = case.valid;
        mislabeled_rate.monthly_rate = Some(eur_rate);
        let mut unsupported_window = case.valid;
        let mut missing_scope = case.valid;
        missing_scope.dependency_scope_complete = None;
        let mut incomplete_scope = case.valid;
        incomplete_scope.dependency_scope_complete = Some(false);
        let adverse = [
            (missing_signal, missing_signal_unknown),
            (missing_window, Unknown::MissingObservationWindow),
            (missing_observations, Unknown::MissingObservations),
            (short_window, Unknown::ShortLookback),
            (missing_scope, Unknown::MissingDependencyScope),
            (incomplete_scope, Unknown::IncompleteDependencyScope),
        ];
        let rejected_currency = one(&case, mislabeled_rate)?;
        assert!(matches!(
            rejected_currency.outcome,
            Outcome::Match {
                component: Component::Unpriced(Unpriced::UnsupportedCurrency),
                ..
            }
        ));
        assert_header_only(&publish(&rejected_currency)?);
        for (evidence, unknown) in adverse {
            let accepted = one(&case, case.valid)?;
            assert_eq!(
                publish(&accepted)?,
                format!("{SAVINGS_CSV_HEADER}{EXPECTED_ROW}")
            );
            let rejected = one(&case, evidence)?;
            assert_eq!(rejected.check, case.check);
            assert_eq!(rejected.outcome, Outcome::NotAssessed(unknown));
            assert_eq!(rejected.remediation(), None);
            assert_header_only(&publish(&rejected)?);
            let recovered = one(&case, case.valid)?;
            assert_priced(&recovered);
            assert_eq!(
                publish(&recovered)?,
                format!("{SAVINGS_CSV_HEADER}{EXPECTED_ROW}")
            );
        }
    }
    Ok(())
}

#[test]
fn active_counterexample_is_rejected_after_a_valid_case() -> Result<(), Box<dyn Error>> {
    for case in try_case!(cases()) {
        let accepted = one(&case, case.valid)?;
        assert_eq!(
            publish(&accepted)?,
            format!("{SAVINGS_CSV_HEADER}{EXPECTED_ROW}")
        );
        let rejected = one(&case, case.active)?;
        assert_eq!(
            rejected.outcome,
            Outcome::NoMatch(Exclusion::ActiveCounterexample)
        );
        assert_eq!(rejected.remediation(), None);
        assert_header_only(&publish(&rejected)?);
        let recovered = one(&case, case.valid)?;
        assert_priced(&recovered);
        assert_eq!(
            publish(&recovered)?,
            format!("{SAVINGS_CSV_HEADER}{EXPECTED_ROW}")
        );
    }
    Ok(())
}

#[test]
fn protection_and_retention_block_guidance_for_both_ids() -> Result<(), Box<dyn Error>> {
    for case in try_case!(cases()) {
        for (protected, retained, exclusion) in [
            (true, false, Exclusion::Protected),
            (false, true, Exclusion::Retained),
        ] {
            let mut evidence = case.valid;
            evidence.protected = protected;
            evidence.retained = retained;
            let assessment = one(&case, evidence)?;
            assert_eq!(assessment.outcome, Outcome::NoMatch(exclusion));
            assert_eq!(assessment.remediation(), None);

            let key = volume_key(assessment.subject_key)?;
            let no_finding = view_for_findings(&assessment, &[], &key)?;
            assert_header_only(&project(&assessment, &no_finding)?);

            let recovered = one(&case, case.valid)?;
            assert_priced(&recovered);
            assert_eq!(
                publish(&recovered)?,
                format!("{SAVINGS_CSV_HEADER}{EXPECTED_ROW}")
            );
        }
    }
    Ok(())
}

#[test]
fn unpriced_matches_keep_an_explicit_reason_without_a_billing_claim() -> Result<(), Box<dyn Error>>
{
    for case in try_case!(cases()) {
        let mut evidence = case.valid;
        evidence.monthly_rate = None;
        let assessment = one(&case, evidence)?;
        assert_eq!(
            assessment.outcome,
            Outcome::Match {
                check: case.check,
                observed_days: case.threshold,
                component: Component::Unpriced(Unpriced::MissingRate),
            }
        );
        assert!(assessment.remediation().is_some());
        assert_header_only(&publish(&assessment)?);
    }
    Ok(())
}

#[test]
fn ambiguous_current_identities_reject_both_orders_and_recover_cleanly()
-> Result<(), Box<dyn Error>> {
    for case in try_case!(cases()) {
        let assessment = one(&case, case.valid)?;
        let key = assessment.resource.clone();
        let first = finding_with_reference(&assessment, EXPECTED_MICROS_U64, [5; 32])?;
        let second = finding_with_reference(&assessment, EXPECTED_MICROS_U64, [6; 32])?;
        for findings in [[&first, &second], [&second, &first]] {
            let view = view_for_findings(&assessment, &findings, &key)?;
            assert_eq!(
                savings::current_finding(
                    view.sections(),
                    "webs05-consumer",
                    RULE_VERSION,
                    assessment.subject_key,
                    &assessment.resource,
                    PERIOD,
                    assessment.check,
                ),
                Err(ProjectionError::IdentityNotBound)
            );
            let safe = safe_report(&view)?;
            assert!(matches!(
                savings::project_assessment_csv(
                    &assessment,
                    &view,
                    &safe,
                    "webs05-consumer",
                    RULE_VERSION,
                    PERIOD,
                    "USD",
                    BillingPeriod::Monthly,
                ),
                Err(savings::AssessmentProjectionError::Projection(
                    ProjectionError::IdentityNotBound
                ))
            ));
        }
        let recovered = view_for(&assessment, &first, &key)?;
        assert_eq!(
            project(&assessment, &recovered)?,
            format!("{SAVINGS_CSV_HEADER}{EXPECTED_ROW}")
        );
    }
    Ok(())
}

#[test]
fn conflicting_duplicates_reject_the_whole_batch() -> Result<(), Box<dyn Error>> {
    for case in try_case!(cases()) {
        let mut conflicting = case.valid;
        conflicting.provisioned_gib = Some(PROVISIONED_GIB + 1);
        assert_eq!(
            assess_observations(&[
                observation(&case, case.check, case.valid)?,
                observation(&case, case.check, conflicting)?,
            ]),
            Err(AssessmentError::ConflictingEvidence)
        );
        let recovered = one(&case, case.valid)?;
        assert_eq!(
            publish(&recovered)?,
            format!("{SAVINGS_CSV_HEADER}{EXPECTED_ROW}")
        );
    }
    Ok(())
}

#[test]
fn batch_observations_reach_csv_for_both_ids_once_per_subject() -> Result<(), Box<dyn Error>> {
    let mut cases = cases().into_iter();
    let stopped = cases.next().ok_or("stopped case missing")?;
    let unclaimed = cases.next().ok_or("unclaimed case missing")?;
    let observations = [
        observation(&stopped, stopped.check, stopped.valid)?,
        observation(&stopped, stopped.check, stopped.valid)?,
        observation(&unclaimed, unclaimed.check, unclaimed.valid)?,
    ];
    let assessments = assess_observations(&observations)?;
    let first = assessments.first().ok_or("first assessment missing")?;
    let second = assessments.get(1).ok_or("second assessment missing")?;
    let micros = EXPECTED_MICROS_U64;
    let first_finding = finding_for(first, micros)?;
    let second_finding = finding_for(second, micros)?;
    let keys = [first.resource.clone(), second.resource.clone()];
    let findings = [&first_finding, &second_finding];
    let view = view_for_batch(&findings, &keys)?;
    let safe = safe_report(&view)?;
    let csv = savings::project_observations_csv(
        &observations,
        &view,
        &safe,
        "webs05-consumer",
        RULE_VERSION,
        PERIOD,
        "USD",
        BillingPeriod::Monthly,
    )?;
    assert_eq!(csv.matches(EXPECTED_ROW).count(), 2);
    assert_eq!(csv.matches(SAVINGS_CSV_HEADER).count(), 1);
    Ok(())
}

#[test]
fn monthly_rate_rejects_annual_projection_then_recovers() -> Result<(), Box<dyn Error>> {
    let case = cases().into_iter().next().ok_or("case missing")?;
    let assessment = one(&case, case.valid)?;
    let key = volume_key(assessment.subject_key)?;
    let finding = finding_for(&assessment, EXPECTED_MICROS_U64)?;
    let view = view_for(&assessment, &finding, &key)?;
    let safe = safe_report(&view)?;
    let observations = [observation(&case, case.check, case.valid)?];
    assert!(matches!(
        savings::project_observations_csv(
            &observations,
            &view,
            &safe,
            "webs05-consumer",
            RULE_VERSION,
            PERIOD,
            "USD",
            BillingPeriod::Annual,
        ),
        Err(savings::AssessmentProjectionError::Projection(
            ProjectionError::BillingPeriodMismatch
        ))
    ));
    assert_eq!(
        savings::project_observations_csv(
            &observations,
            &view,
            &safe,
            "webs05-consumer",
            RULE_VERSION,
            PERIOD,
            "USD",
            BillingPeriod::Monthly,
        )?,
        format!("{SAVINGS_CSV_HEADER}{EXPECTED_ROW}")
    );
    Ok(())
}

#[test]
fn batch_adverse_observation_clears_csv_then_fresh_batch_recovers() -> Result<(), Box<dyn Error>> {
    let case = cases().into_iter().next().ok_or("case missing")?;
    let key = volume_key(case.subject)?;
    let assessment = one(&case, case.valid)?;
    let finding = finding_for(&assessment, EXPECTED_MICROS_U64)?;
    let view = view_for(&assessment, &finding, &key)?;
    let safe = safe_report(&view)?;
    let valid = [observation(&case, case.check, case.valid)?];
    let mut adverse_evidence = case.valid;
    adverse_evidence.observation_window_days = None;
    let adverse = [observation(&case, case.check, adverse_evidence)?];
    let project_batch = |observations: &[Observation<'_>]| {
        savings::project_observations_csv(
            observations,
            &view,
            &safe,
            "webs05-consumer",
            RULE_VERSION,
            PERIOD,
            "USD",
            BillingPeriod::Monthly,
        )
    };
    assert_eq!(
        project_batch(&valid)?,
        format!("{SAVINGS_CSV_HEADER}{EXPECTED_ROW}")
    );
    assert_eq!(project_batch(&adverse)?, SAVINGS_CSV_HEADER);
    assert_eq!(
        project_batch(&valid)?,
        format!("{SAVINGS_CSV_HEADER}{EXPECTED_ROW}")
    );
    Ok(())
}

#[test]
fn non_usd_rate_evidence_and_labels_reject_then_recover() -> Result<(), Box<dyn Error>> {
    for case in try_case!(cases()) {
        let assessment = one(&case, case.valid)?;
        let key = volume_key(assessment.subject_key)?;
        let finding = finding_for(&assessment, EXPECTED_MICROS_U64)?;
        let view = view_for(&assessment, &finding, &key)?;
        let safe = safe_report(&view)?;
        assert!(matches!(
            savings::project_assessment_csv(
                &assessment,
                &view,
                &safe,
                "webs05-consumer",
                RULE_VERSION,
                PERIOD,
                "EUR",
                BillingPeriod::Monthly,
            ),
            Err(savings::AssessmentProjectionError::Projection(
                ProjectionError::CurrencyMismatch
            ))
        ));
        for (currency, reason) in [
            (Some(Currency::EUR), Unpriced::UnsupportedCurrency),
            (None, Unpriced::MissingRate),
        ] {
            let mut unsupported = case.valid;
            unsupported.monthly_rate = currency.map(monthly_rate);
            let unpriced = one(&case, unsupported)?;
            assert_eq!(
                unpriced.outcome,
                Outcome::Match {
                    check: case.check,
                    observed_days: case.threshold,
                    component: Component::Unpriced(reason),
                }
            );
            assert_eq!(
                savings::project_assessment_csv(
                    &unpriced,
                    &view,
                    &safe,
                    "webs05-consumer",
                    RULE_VERSION,
                    PERIOD,
                    "USD",
                    BillingPeriod::Monthly,
                )?,
                SAVINGS_CSV_HEADER
            );
        }
        assert_eq!(
            project(&assessment, &view)?,
            format!("{SAVINGS_CSV_HEADER}{EXPECTED_ROW}")
        );
    }
    Ok(())
}
