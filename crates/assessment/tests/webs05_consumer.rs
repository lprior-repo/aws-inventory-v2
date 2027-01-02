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
    AttachmentObservation, BoundSignal, CheckId, ClaimObservation, ClaimState, Component, Evidence,
    Exclusion, InstanceState, KubernetesReferenceState, MonthlyRateEvidence, Outcome, ResourceKind,
    Unknown, Unpriced, VolumeApiName,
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
const EXPECTED_MICROS: i128 = 320_000;
const EXPECTED_MICROS_U64: u64 = 320_000;
const EXPECTED_AMOUNT: &str = "0.320000";
const EXPECTED_ROW: &str = "123456789012,0.320000,USD,monthly,known\r\n";
const SOURCE: &[u8] = b"cur://webs05-consumer";

macro_rules! ensure_eq {
    ($left:expr, $right:expr $(,)?) => {{
        if $left != $right {
            return Err(format!(
                "assertion failed: {} == {}",
                stringify!($left),
                stringify!($right)
            )
            .into());
        }
    }};
    ($left:expr, $right:expr, $($message:tt)+) => {{
        if $left != $right {
            return Err(format!($($message)+).into());
        }
    }};
}

macro_rules! ensure {
    ($condition:expr $(,)?) => {{
        if !$condition {
            return Err(format!(
                "assertion failed: {}",
                stringify!($condition)
            )
            .into());
        }
    }};
    ($condition:expr, $($message:tt)+) => {{
        if !$condition {
            return Err(format!($($message)+).into());
        }
    }};
}

macro_rules! ensure_ne {
    ($left:expr, $right:expr $(,)?) => {{
        if $left == $right {
            return Err(format!(
                "assertion failed: {} != {}",
                stringify!($left),
                stringify!($right)
            )
            .into());
        }
    }};
}

fn projection_context(
    currency: &str,
    billing_period: BillingPeriod,
) -> savings::ProjectionContext<'_> {
    savings::ProjectionContext {
        section_id: "webs05-consumer",
        rule_version: RULE_VERSION,
        period: PERIOD,
        currency,
        billing_period,
    }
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
    monthly_rate_in_region(currency, "us-east-1")
}

fn monthly_rate_in_region(
    currency: Currency,
    region: &str,
) -> Result<MonthlyRateEvidence, Box<dyn Error>> {
    rate_for_usage_type(currency, Some("EBS:VolumeUsage.gp3"), region)
        .ok_or_else(|| "fixture rate has an invalid EBS capacity meter".into())
}

fn rate_for_usage_type(
    currency: Currency,
    usage_type: Option<&str>,
    region: &str,
) -> Option<MonthlyRateEvidence> {
    let parsed_region = Region::parse(region).ok()?;
    let mut offer = serde_json::json!({
        "formatVersion": "v1.0",
        "publicationDate": "2026-01-15T00:00:00Z",
        "products": {"WEB-S05": {"sku": "WEB-S05", "productFamily": "Storage", "attributes": {"regionCode": parsed_region.as_str(), "servicecode": "AmazonEC2", "volumeApiName": "gp3"}}},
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
    if let Some(present_usage_type) = usage_type {
        let products = offer.get_mut("products")?.as_object_mut()?;
        let product = products.get_mut("WEB-S05")?.as_object_mut()?;
        let attributes = product.get_mut("attributes")?.as_object_mut()?;
        attributes.insert(
            "usagetype".to_owned(),
            serde_json::json!(present_usage_type),
        );
    }
    let bytes = serde_json::to_vec(&offer).ok()?;
    let index = ingest_offer_file(Partition::Aws, parsed_region.clone(), &bytes).ok()?;
    let at = PriceInstant::parse("2025-06-01T00:00:00Z").ok()?;
    let resolved = resolve_rate(
        &index,
        RateQuery {
            region: &parsed_region,
            sku: "WEB-S05",
            dimensions: &[
                ("regionCode", parsed_region.as_str()),
                ("servicecode", "AmazonEC2"),
                ("volumeApiName", "gp3"),
                ("usagetype", usage_type?),
            ],
            term_type: "OnDemand",
            dimension_code: "WEB-S05.TERM.RATE",
            currency,
            at,
            tier: 0,
        },
    )
    .ok()?;
    MonthlyRateEvidence::from_resolved(resolved, &parsed_region, at, "WEB-S05", VolumeApiName::Gp3)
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
        instance_volume_attached: instance_state.map(|state| state == InstanceState::Stopped),
        claim_state,
        kubernetes_references: Some(KubernetesReferenceState::Unreferenced),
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
    let stopped = evidence(Some(InstanceState::Stopped), None, 31, 90)?;
    let mut stopped_active = stopped;
    stopped_active.instance_state = Some(InstanceState::Running);
    let unclaimed = evidence(None, Some(ClaimState::Released), 31, 90)?;
    let mut unclaimed_active = unclaimed;
    unclaimed_active.claim_state = Some(ClaimState::Bound);
    unclaimed_active.kubernetes_references = Some(KubernetesReferenceState::Referenced);
    Ok([
        Case {
            check: STOPPED,
            subject: b"vol-0web05stopped",
            resource: volume_key(b"vol-0web05stopped")?,
            threshold: 31,
            window: 90,
            valid: stopped,
            active: stopped_active,
        },
        Case {
            check: UNCLAIMED,
            subject: b"vol-0web05unclaimed",
            resource: volume_key(b"vol-0web05unclaimed")?,
            threshold: 31,
            window: 90,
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

fn relation(
    resource: &ResourceKey,
    check: CheckId,
    evidence: Evidence,
) -> Result<BoundSignal, Box<dyn Error>> {
    let reference = EvidenceReference::from_bytes([5; 32]);
    match check {
        STOPPED => {
            let instance = ResourceKey {
                account: resource.account.clone(),
                region: resource.region.clone(),
                kind: Kind::parse("AWS::EC2::Instance")?,
                id: ResourceId::parse("i-0123456789abcdef0")?,
            };
            Ok(BoundSignal::attachment(
                resource,
                resource.id.as_str(),
                &instance,
                reference,
                AttachmentObservation {
                    state: evidence.instance_state,
                    observation_window_days: evidence.observation_window_days,
                    observed_days: evidence.observed_days,
                    dependency_scope_complete: evidence.dependency_scope_complete,
                    observed_at_ms: OBSERVED_AT_MS,
                },
            )?)
        }
        UNCLAIMED => Ok(BoundSignal::claim(
            resource,
            resource.id.as_str(),
            "cluster-1",
            "default",
            "pvc-uid-1",
            reference,
            ClaimObservation {
                state: evidence.claim_state,
                references: evidence.kubernetes_references,
                observation_window_days: evidence.observation_window_days,
                observed_days: evidence.observed_days,
                dependency_scope_complete: evidence.dependency_scope_complete,
                observed_at_ms: OBSERVED_AT_MS,
            },
        )?),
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
        signal: Some(relation(&case.resource, check, evidence)?),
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
    let resource = volume_key_in_region(case.subject, region)?;
    let mut observation = observation(case, case.check, evidence)?;
    observation.resource = resource.clone();
    observation.signal = Some(relation(&resource, case.check, evidence)?);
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
    let scope_capacity = 4usize
        .checked_add(assessment.resource.account.as_str().len())
        .ok_or("account scope capacity overflow")?;
    scope.try_reserve_exact(scope_capacity)?;
    scope.extend_from_slice(b"aws/");
    scope.extend_from_slice(assessment.resource.account.as_str().as_bytes());
    let envelope = Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
        context: EvidenceContext::known(Eligibility::Eligible, &scope)?,
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: OBSERVED_AT_MS,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Gross { usd_micros },
    })?;
    Ok(Finding::new(
        &inventory_assessment::evidence::fact::FindingInput {
            rule_id: assessment.rule_id().as_bytes(),
            rule_version: RULE_VERSION,
            subject_key: assessment.subject_key,
            evidence_source: source,
            evidence_reference: EvidenceReference::from_bytes(reference),
            period: PERIOD,
            envelope,
        },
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

fn safe_report<'data>(
    view: &AssessmentView<'data>,
) -> Result<ShareSafeReport<'data>, Box<dyn Error>> {
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
    Ok(share_view(view, &policy)?)
}

fn view_for_batch<'a>(
    findings: &[&'a Finding],
    keys: &'a [ResourceKey],
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let sources: Vec<_> = findings
        .iter()
        .map(|finding| finding.evidence_source())
        .collect();
    let mut unique_resources: Vec<(&ResourceKey, &[u8])> = Vec::new();
    for (key, source) in keys.iter().zip(&sources) {
        if !unique_resources
            .iter()
            .any(|(existing, _)| *existing == key)
        {
            unique_resources.push((key, *source));
        }
    }
    let coverage: Vec<_> = unique_resources
        .iter()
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
                eligible: u32::try_from(unique_resources.len())?,
                observed: u32::try_from(unique_resources.len())?,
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
        projection_context(currency, billing_period),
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
        signal: assessment.signal.clone(),
        evidence: assessment.evidence,
    };
    Ok(savings::project_observations_csv(
        &[observation],
        &view,
        &safe,
        projection_context("USD", BillingPeriod::Monthly),
    )?)
}

fn assert_priced(assessment: &Assessment<'_>) -> Result<(), Box<dyn Error>> {
    ensure!(matches!(
        assessment.outcome,
        Outcome::Match {
            check,
            observed_days,
            component: Component::Priced { monthly_micros: EXPECTED_MICROS },
        } if check == assessment.check && Some(observed_days) == assessment.evidence.observed_days
    ));
    ensure!(assessment.remediation().is_some());
    Ok(())
}

fn assert_header_only(csv: &str) -> Result<(), Box<dyn Error>> {
    ensure_eq!(csv, SAVINGS_CSV_HEADER);
    ensure!(!csv.contains(EXPECTED_AMOUNT));
    ensure!(!csv.contains(",0,"));
    Ok(())
}

#[test]
fn unbound_claim_is_priced_through_public_assessment_and_csv() -> Result<(), Box<dyn Error>> {
    let case = cases()?
        .into_iter()
        .nth(1)
        .ok_or("unclaimed case missing")?;
    let mut unbound_evidence = case.valid;
    unbound_evidence.claim_state = Some(ClaimState::Unbound);
    let assessment = one(&case, unbound_evidence)?;
    ensure!(matches!(
        assessment.outcome,
        Outcome::Match {
            check: UNCLAIMED,
            component: Component::Priced {
                monthly_micros: EXPECTED_MICROS
            },
            ..
        }
    ));
    ensure_eq!(
        publish(&assessment)?,
        format!("{SAVINGS_CSV_HEADER}{EXPECTED_ROW}")
    );
    Ok(())
}

#[test]
fn rate_from_another_region_cannot_be_priced_or_published() -> Result<(), Box<dyn Error>> {
    let [case, _] = cases()?;

    let assessment = one_in_region(&case, case.valid, "us-west-2")?;
    ensure_eq!(
        assessment.outcome,
        Outcome::NotAssessed(Unknown::PriceRegionMismatch)
    );
    assert_header_only(&publish(&assessment)?)?;
    Ok(())
}

#[test]
fn bound_relation_rejects_cross_volume_region_and_stale_reference() -> Result<(), Box<dyn Error>> {
    let [case, _] = cases()?;
    let valid = observation(&case, case.check, case.valid)?;
    let assessment = assess_observations(&[valid.clone()])?
        .into_iter()
        .next()
        .ok_or("bound assessment missing")?;
    assert_priced(&assessment)?;

    let mut cross_volume = valid.clone();
    cross_volume.resource = volume_key(b"vol-0web05other")?;
    ensure_eq!(
        assess_observations(&[cross_volume]),
        Err(AssessmentError::RelationIdentityMismatch)
    );
    let mut cross_check = valid.clone();
    cross_check.check = sibling(case.check);
    ensure_eq!(
        assess_observations(&[cross_check]),
        Err(AssessmentError::RelationIdentityMismatch)
    );

    if case.check == STOPPED {
        let mut wrong_region = valid.clone();
        wrong_region.resource = volume_key_in_region(case.subject, "us-west-2")?;
        ensure_eq!(
            assess_observations(&[wrong_region]),
            Err(AssessmentError::RelationIdentityMismatch)
        );

        let wrong_instance = ResourceKey {
            account: case.resource.account.clone(),
            region: Region::parse("us-west-2")?,
            kind: Kind::parse("AWS::EC2::Instance")?,
            id: ResourceId::parse("i-0123456789abcdef0")?,
        };
        ensure_eq!(
            BoundSignal::attachment(
                &case.resource,
                case.resource.id.as_str(),
                &wrong_instance,
                EvidenceReference::from_bytes([5; 32]),
                AttachmentObservation {
                    state: Some(InstanceState::Stopped),
                    observation_window_days: Some(90),
                    observed_days: Some(31),
                    dependency_scope_complete: Some(true),
                    observed_at_ms: OBSERVED_AT_MS,
                },
            ),
            Err(inventory_assessment::waste::webs05::BoundSignalError::AttachmentScopeMismatch)
        );
        let wrong_account_instance = ResourceKey {
            account: AccountId::parse("999999999999")?,
            region: case.resource.region.clone(),
            kind: Kind::parse("AWS::EC2::Instance")?,
            id: ResourceId::parse("i-0123456789abcdef0")?,
        };
        ensure_eq!(
            BoundSignal::attachment(
                &case.resource,
                case.resource.id.as_str(),
                &wrong_account_instance,
                EvidenceReference::from_bytes([5; 32]),
                AttachmentObservation {
                    state: Some(InstanceState::Stopped),
                    observation_window_days: Some(90),
                    observed_days: Some(31),
                    dependency_scope_complete: Some(true),
                    observed_at_ms: OBSERVED_AT_MS,
                },
            ),
            Err(inventory_assessment::waste::webs05::BoundSignalError::AttachmentScopeMismatch)
        );
    } else {
        let mismatched_handle = BoundSignal::claim(
            &case.resource,
            "vol-0web05other",
            "cluster-1",
            "default",
            "pvc-uid-1",
            EvidenceReference::from_bytes([5; 32]),
            ClaimObservation {
                state: Some(ClaimState::Released),
                references: Some(KubernetesReferenceState::Unreferenced),
                observation_window_days: Some(90),
                observed_days: Some(31),
                dependency_scope_complete: Some(true),
                observed_at_ms: OBSERVED_AT_MS,
            },
        );
        ensure_eq!(
            mismatched_handle,
            Err(inventory_assessment::waste::webs05::BoundSignalError::TargetMismatch)
        );
        let invalid_identity = BoundSignal::claim(
            &case.resource,
            case.resource.id.as_str(),
            "",
            "default",
            "pvc-uid-1",
            EvidenceReference::from_bytes([5; 32]),
            ClaimObservation {
                state: Some(ClaimState::Released),
                references: Some(KubernetesReferenceState::Unreferenced),
                observation_window_days: Some(90),
                observed_days: Some(31),
                dependency_scope_complete: Some(true),
                observed_at_ms: OBSERVED_AT_MS,
            },
        );
        ensure_eq!(
            invalid_identity,
            Err(inventory_assessment::waste::webs05::BoundSignalError::InvalidClaimIdentity)
        );
    }

    let wrong_reference = finding_with_reference(&assessment, EXPECTED_MICROS_U64, [6; 32])?;
    let wrong_reference_view = view_for(&assessment, &wrong_reference, &assessment.resource)?;
    let safe = safe_report(&wrong_reference_view)?;
    ensure!(matches!(
        savings::project_assessment_csv(
            &assessment,
            &wrong_reference_view,
            &safe,
            projection_context("USD", BillingPeriod::Monthly),
        ),
        Err(savings::AssessmentProjectionError::Projection(
            ProjectionError::RelationEvidenceMismatch
        ))
    ));

    let stale_reference =
        finding_with_reference_and_source(&assessment, EXPECTED_MICROS_U64, [5; 32], SOURCE)?;
    let stale_time_signal = match case.check {
        STOPPED => BoundSignal::attachment(
            &case.resource,
            case.resource.id.as_str(),
            &ResourceKey {
                account: case.resource.account.clone(),
                region: case.resource.region.clone(),
                kind: Kind::parse("AWS::EC2::Instance")?,
                id: ResourceId::parse("i-0123456789abcdef0")?,
            },
            EvidenceReference::from_bytes([5; 32]),
            AttachmentObservation {
                state: Some(InstanceState::Stopped),
                observation_window_days: Some(90),
                observed_days: Some(31),
                dependency_scope_complete: Some(true),
                observed_at_ms: OBSERVED_AT_MS - 1,
            },
        )?,
        UNCLAIMED => BoundSignal::claim(
            &case.resource,
            case.resource.id.as_str(),
            "cluster-1",
            "default",
            "pvc-uid-1",
            EvidenceReference::from_bytes([5; 32]),
            ClaimObservation {
                state: Some(ClaimState::Released),
                references: Some(KubernetesReferenceState::Unreferenced),
                observation_window_days: Some(90),
                observed_days: Some(31),
                dependency_scope_complete: Some(true),
                observed_at_ms: OBSERVED_AT_MS - 1,
            },
        )?,
    };
    let stale_assessment = assess_observations(&[Observation {
        signal: Some(stale_time_signal),
        ..valid
    }])?
    .into_iter()
    .next()
    .ok_or("stale assessment missing")?;
    let stale_view = view_for(
        &stale_assessment,
        &stale_reference,
        &stale_assessment.resource,
    )?;
    let stale_safe = safe_report(&stale_view)?;
    ensure!(matches!(
        savings::project_assessment_csv(
            &stale_assessment,
            &stale_view,
            &stale_safe,
            projection_context("USD", BillingPeriod::Monthly),
        ),
        Err(savings::AssessmentProjectionError::Projection(
            ProjectionError::RelationEvidenceMismatch
        ))
    ));

    let mut missing = observation(&case, case.check, case.valid)?;
    missing.signal = None;
    let missing_assessment = assess_observations(&[missing])?
        .into_iter()
        .next()
        .ok_or("missing-signal assessment missing")?;
    ensure_eq!(
        missing_assessment.outcome,
        Outcome::NotAssessed(match case.check {
            STOPPED => Unknown::MissingVolumeAttachment,
            UNCLAIMED => Unknown::MissingKubernetesReferences,
        })
    );
    assert_header_only(&publish(&missing_assessment)?)?;

    let recovered = one(&case, case.valid)?;
    assert_priced(&recovered)?;
    ensure_eq!(
        publish(&recovered)?,
        format!("{SAVINGS_CSV_HEADER}{EXPECTED_ROW}")
    );
    Ok(())
}

#[test]
fn non_ebs_resource_kind_cannot_publish_after_a_valid_assessment() -> Result<(), Box<dyn Error>> {
    let [case, _] = cases()?;
    let accepted = one(&case, case.valid)?;
    ensure_eq!(
        publish(&accepted)?,
        format!("{SAVINGS_CSV_HEADER}{EXPECTED_ROW}")
    );

    let mut wrong_kind = observation(&case, case.check, case.valid)?;
    wrong_kind.resource.kind = Kind::parse("AWS::RDS::DBInstance")?;
    wrong_kind.signal = None;
    let rejected = assess_observations(&[wrong_kind])?
        .into_iter()
        .next()
        .ok_or("wrong-kind assessment missing")?;
    ensure_eq!(rejected.resource.kind.as_str(), "AWS::RDS::DBInstance");
    ensure_eq!(rejected.outcome, Outcome::NoMatch(Exclusion::WrongKind));
    ensure_eq!(rejected.remediation(), None);
    assert_header_only(&publish(&rejected)?)?;
    Ok(())
}

#[test]
fn unclaimed_gp2_volume_with_gp3_rate_is_unpriced_at_public_boundary() -> Result<(), Box<dyn Error>>
{
    let [_, case] = cases()?;
    let accepted = one(&case, case.valid)?;
    ensure_eq!(
        publish(&accepted)?,
        format!("{SAVINGS_CSV_HEADER}{EXPECTED_ROW}")
    );

    let mut mismatched_volume = case.valid;
    mismatched_volume.volume_api_name = Some(VolumeApiName::Gp2);
    let rejected = one(&case, mismatched_volume)?;
    ensure_eq!(rejected.resource.kind.as_str(), "AWS::EC2::Volume");
    ensure!(matches!(
        rejected.outcome,
        Outcome::Match {
            check: UNCLAIMED,
            component: Component::Unpriced(Unpriced::MissingRate),
            ..
        }
    ));
    assert_header_only(&publish(&rejected)?)?;
    Ok(())
}

#[test]
fn capacity_meter_rejection_is_publicly_unpriced() -> Result<(), Box<dyn Error>> {
    ensure!(rate_for_usage_type(Currency::USD, None, "us-east-1").is_none());
    ensure!(rate_for_usage_type(Currency::USD, Some("EBS:VolumeUsage.gp2"), "us-east-1").is_none());
    ensure!(
        rate_for_usage_type(
            Currency::USD,
            Some("EBS:VolumeUsage.gp3-extra"),
            "us-east-1"
        )
        .is_none()
    );

    let [case, _] = cases()?;
    let mut missing = case.valid;
    missing.volume_api_name = None;
    let assessed = one(&case, missing)?;
    ensure!(matches!(
        assessed.outcome,
        Outcome::Match {
            component: Component::Unpriced(Unpriced::MissingRate),
            ..
        }
    ));
    assert_header_only(&publish(&assessed)?)?;

    let mut wrong_meter = case.valid;
    wrong_meter.volume_api_name = Some(VolumeApiName::Gp2);
    let resolved_assessed = one(&case, wrong_meter)?;
    ensure!(matches!(
        resolved_assessed.outcome,
        Outcome::Match {
            component: Component::Unpriced(Unpriced::MissingRate),
            ..
        }
    ));
    assert_header_only(&publish(&resolved_assessed)?)?;
    Ok(())
}

#[test]
fn same_volume_storage_savings_are_credited_once_in_both_orders() -> Result<(), Box<dyn Error>> {
    let subject = b"vol-0web05shared";
    let shared_evidence = evidence(
        Some(InstanceState::Stopped),
        Some(ClaimState::Released),
        31,
        90,
    )?;
    let resource = volume_key(subject)?;
    let observations = [
        Observation {
            subject_key: subject,
            resource: resource.clone(),
            check: STOPPED,
            signal: Some(relation(&resource, STOPPED, shared_evidence)?),
            evidence: shared_evidence,
        },
        Observation {
            subject_key: subject,
            resource: resource.clone(),
            check: UNCLAIMED,
            signal: Some(relation(&resource, UNCLAIMED, shared_evidence)?),
            evidence: shared_evidence,
        },
    ];
    let [first_observation, second_observation] = observations;
    for ordered in [
        [first_observation.clone(), second_observation.clone()],
        [second_observation, first_observation],
    ] {
        let assessments = assess_observations(&ordered)?;
        ensure_eq!(assessments.len(), 2);
        for assessment in &assessments {
            assert_priced(assessment)?;
        }

        let first = assessments.first().ok_or("first assessment missing")?;
        let second = assessments.get(1).ok_or("second assessment missing")?;
        let micros = EXPECTED_MICROS_U64;
        let findings = [
            finding_for_resource(first, micros, b"inventory://shared")?,
            finding_for_resource(second, micros, b"inventory://shared")?,
        ];
        let [first_finding, second_finding] = findings;
        let references = [&first_finding, &second_finding];
        let keys = [first.resource.clone(), second.resource.clone()];
        let view = view_for_batch(&references, &keys)?;
        let safe = safe_report(&view)?;
        let csv = savings::project_observations_csv(
            &ordered,
            &view,
            &safe,
            projection_context("USD", BillingPeriod::Monthly),
        )?;
        ensure_eq!(csv, format!("{SAVINGS_CSV_HEADER}{EXPECTED_ROW}"));
    }
    Ok(())
}

#[test]
fn scoped_resource_identity_separates_shared_local_ids_across_regions() -> Result<(), Box<dyn Error>>
{
    let subject = b"vol-0web05regional";
    let first_resource = volume_key_in_region(subject, "us-east-1")?;
    let second_resource = volume_key_in_region(subject, "us-west-2")?;
    let mut first_evidence = evidence(Some(InstanceState::Stopped), None, 31, 90)?;
    first_evidence.provisioned_gib = Some(40);
    first_evidence.priced_gib = Some(40);
    let mut second_region_evidence = first_evidence;
    second_region_evidence.monthly_rate = Some(monthly_rate_in_region(Currency::USD, "us-west-2")?);
    let first = Observation {
        subject_key: subject,
        resource: first_resource.clone(),
        check: STOPPED,
        signal: Some(relation(&first_resource, STOPPED, first_evidence)?),
        evidence: first_evidence,
    };
    let same_evidence_in_other_scope = Observation {
        subject_key: subject,
        resource: second_resource.clone(),
        check: STOPPED,
        signal: Some(relation(&second_resource, STOPPED, second_region_evidence)?),
        evidence: second_region_evidence,
    };
    let same_evidence_scopes = [first.clone(), same_evidence_in_other_scope];
    let same_evidence_assessments = assess_observations(&same_evidence_scopes)?;
    ensure_eq!(same_evidence_assessments.len(), 2);
    let mut same_evidence_iter = same_evidence_assessments.iter();
    let same_evidence_first = same_evidence_iter
        .next()
        .ok_or("same-evidence first assessment missing")?;
    let same_evidence_second = same_evidence_iter
        .next()
        .ok_or("same-evidence second assessment missing")?;
    ensure_eq!(
        same_evidence_first.evidence.provisioned_gib,
        same_evidence_second.evidence.provisioned_gib,
    );
    ensure_eq!(
        same_evidence_first.evidence.priced_gib,
        same_evidence_second.evidence.priced_gib,
    );
    ensure_ne!(
        same_evidence_first.evidence.monthly_rate,
        same_evidence_second.evidence.monthly_rate,
    );
    ensure_eq!(same_evidence_first.check, same_evidence_second.check);
    ensure_eq!(same_evidence_first.outcome, same_evidence_second.outcome,);
    ensure_ne!(same_evidence_first.resource, same_evidence_second.resource);
    let same_evidence_findings = [
        finding_for_resource(same_evidence_first, 320_000, b"inventory://east-same")?,
        finding_for_resource(same_evidence_second, 320_000, b"inventory://west-same")?,
    ];
    let same_evidence_refs = [
        same_evidence_findings
            .first()
            .ok_or("first same-evidence finding missing")?,
        same_evidence_findings
            .get(1)
            .ok_or("second same-evidence finding missing")?,
    ];
    let same_evidence_keys = [first_resource.clone(), second_resource.clone()];
    let same_evidence_view = view_for_batch(&same_evidence_refs, &same_evidence_keys)?;
    let same_evidence_safe = safe_report(&same_evidence_view)?;
    let same_evidence_csv = savings::project_observations_csv(
        &same_evidence_scopes,
        &same_evidence_view,
        &same_evidence_safe,
        projection_context("USD", BillingPeriod::Monthly),
    )?;
    ensure_eq!(
        same_evidence_csv,
        format!("{SAVINGS_CSV_HEADER}{EXPECTED_ROW}{EXPECTED_ROW}"),
    );
    let mut second_evidence = first_evidence;
    second_evidence.provisioned_gib = Some(80);
    second_evidence.priced_gib = Some(80);
    second_evidence.monthly_rate = Some(monthly_rate_in_region(Currency::USD, "us-west-2")?);
    let second = Observation {
        subject_key: subject,
        resource: second_resource.clone(),
        check: STOPPED,
        signal: Some(relation(&second_resource, STOPPED, second_evidence)?),
        evidence: second_evidence,
    };
    let replay = [first.clone(), second.clone(), first.clone()];
    let assessments = assess_observations(&replay)?;
    ensure_eq!(assessments.len(), 2);
    let mut assessment_iter = assessments.iter();
    let first_assessment = assessment_iter
        .next()
        .ok_or("first replay assessment missing")?;
    let second_assessment = assessment_iter
        .next()
        .ok_or("second replay assessment missing")?;
    ensure_eq!(first_assessment.resource, first_resource);
    ensure_eq!(second_assessment.resource, second_resource);
    ensure_eq!(first_assessment.evidence, first.evidence);
    ensure_eq!(second_assessment.evidence, second.evidence);
    let first_finding = finding_for_resource(first_assessment, 320_000, b"inventory://east")?;
    let second_finding = finding_for_resource(second_assessment, 640_000, b"inventory://west")?;
    let second_policy_same_evidence = Observation {
        subject_key: subject,
        resource: first_resource.clone(),
        check: UNCLAIMED,
        signal: Some(relation(&first_resource, UNCLAIMED, first_evidence)?),
        evidence: first_evidence,
    };
    let alternate_policy = [first.clone(), second_policy_same_evidence];
    let alternate_policy_order = [
        alternate_policy
            .get(1)
            .ok_or("second alternate policy observation missing")?
            .clone(),
        alternate_policy
            .first()
            .ok_or("first alternate policy observation missing")?
            .clone(),
    ];
    let alternate_policy_reverse_assessments = assess_observations(&alternate_policy_order)?;
    ensure_eq!(alternate_policy_reverse_assessments.len(), 2);
    let mut reverse_iter = alternate_policy_reverse_assessments.iter();
    let reverse_first = reverse_iter
        .next()
        .ok_or("first reversed policy assessment missing")?;
    let reverse_second = reverse_iter
        .next()
        .ok_or("second reversed policy assessment missing")?;
    ensure_eq!(reverse_first.resource, reverse_second.resource);
    ensure_ne!(reverse_first.check, reverse_second.check);
    let alternate_policy_assessments = assess_observations(&alternate_policy)?;
    ensure_eq!(alternate_policy_assessments.len(), 2);
    let mut policy_iter = alternate_policy_assessments.iter();
    let policy_first = policy_iter
        .next()
        .ok_or("first policy assessment missing")?;
    let policy_second = policy_iter
        .next()
        .ok_or("second policy assessment missing")?;
    ensure_eq!(policy_first.evidence, policy_second.evidence);
    ensure_eq!(policy_first.resource, policy_second.resource);
    ensure_ne!(policy_first.check, policy_second.check);
    let findings = [&first_finding, &second_finding];
    let keys = [first_resource.clone(), second_resource.clone()];
    let view = view_for_batch(&findings, &keys)?;
    let safe = safe_report(&view)?;
    let project_batch = |observations: &[Observation<'_>]| {
        savings::project_observations_csv(
            observations,
            &view,
            &safe,
            projection_context("USD", BillingPeriod::Monthly),
        )
    };
    let csv = project_batch(&replay)?;
    ensure_eq!(
        csv.matches("123456789012,0.320000,USD,monthly,known\r\n")
            .count(),
        1
    );
    ensure_eq!(
        csv.matches("123456789012,0.640000,USD,monthly,known\r\n")
            .count(),
        1
    );

    let mut changed = first_evidence;
    changed.provisioned_gib = Some(41);
    changed.priced_gib = Some(41);
    let conflict = Observation {
        evidence: changed,
        signal: Some(relation(&first_resource, STOPPED, changed)?),
        ..first.clone()
    };
    for ordered in [
        [first.clone(), conflict.clone()],
        [conflict.clone(), first.clone()],
    ] {
        ensure_eq!(
            assess_observations(&ordered),
            Err(AssessmentError::ConflictingEvidence)
        );
    }

    let mut adverse = first_evidence;
    adverse.instance_state = Some(InstanceState::Running);
    let adverse_observation = Observation {
        evidence: adverse,
        signal: Some(relation(&first_resource, STOPPED, adverse)?),
        ..first.clone()
    };
    let adverse_batch = [adverse_observation, second.clone()];
    ensure_eq!(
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
        signal: Some(relation(&first_resource, STOPPED, changed_repriced)?),
        ..first.clone()
    };
    ensure_eq!(
        project_batch(&[recovery, second.clone()])?
            .matches("123456789012,")
            .count(),
        2
    );
    ensure_eq!(project_batch(&replay)?.matches("123456789012,").count(), 2);
    Ok(())
}

#[test]
fn same_capacity_on_distinct_volumes_is_credited_for_each() -> Result<(), Box<dyn Error>> {
    let first_subject = b"vol-0web05first";
    let second_subject = b"vol-0web05second";
    let first_evidence = evidence(
        Some(InstanceState::Stopped),
        Some(ClaimState::Released),
        31,
        90,
    )?;
    let second_evidence = evidence(Some(InstanceState::Stopped), None, 31, 90)?;
    let observations = [
        Observation {
            subject_key: first_subject,
            resource: volume_key(first_subject)?,
            check: STOPPED,
            signal: Some(relation(
                &volume_key(first_subject)?,
                STOPPED,
                first_evidence,
            )?),
            evidence: first_evidence,
        },
        Observation {
            subject_key: first_subject,
            resource: volume_key(first_subject)?,
            check: UNCLAIMED,
            signal: Some(relation(
                &volume_key(first_subject)?,
                UNCLAIMED,
                first_evidence,
            )?),
            evidence: first_evidence,
        },
        Observation {
            subject_key: second_subject,
            resource: volume_key(second_subject)?,
            check: STOPPED,
            signal: Some(relation(
                &volume_key(second_subject)?,
                STOPPED,
                second_evidence,
            )?),
            evidence: second_evidence,
        },
    ];
    let assessments = assess_observations(&observations)?;
    ensure_eq!(assessments.len(), 3);
    for assessment in &assessments {
        assert_priced(assessment)?;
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
    let finding_refs = [&first_finding, &second_finding, &third_finding];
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
        projection_context("USD", BillingPeriod::Monthly),
    )?;
    ensure_eq!(
        csv,
        format!("{SAVINGS_CSV_HEADER}{EXPECTED_ROW}{EXPECTED_ROW}"),
    );
    Ok(())
}

#[test]
fn unclaimed_credit_is_suppressed_only_when_stopped_finding_matches_assessment()
-> Result<(), Box<dyn Error>> {
    let subject = b"vol-0web05mispriced";
    let mut stopped = evidence(
        Some(InstanceState::Stopped),
        Some(ClaimState::Released),
        40,
        90,
    )?;
    stopped.provisioned_gib = Some(40);
    stopped.priced_gib = Some(40);
    let unclaimed = stopped;
    let observations = [
        Observation {
            subject_key: subject,
            resource: volume_key(subject)?,
            check: STOPPED,
            signal: Some(relation(&volume_key(subject)?, STOPPED, stopped)?),
            evidence: stopped,
        },
        Observation {
            subject_key: subject,
            resource: volume_key(subject)?,
            check: UNCLAIMED,
            signal: Some(relation(&volume_key(subject)?, UNCLAIMED, unclaimed)?),
            evidence: unclaimed,
        },
    ];
    let assessments = assess_observations(&observations)?;
    ensure_eq!(assessments.len(), 2);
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
        projection_context("USD", BillingPeriod::Monthly),
    )?;
    ensure_eq!(batch_csv, format!("{SAVINGS_CSV_HEADER}{EXPECTED_ROW}"));

    let standalone_csv = savings::project_assessment_csv(
        unclaimed_assessment,
        &view,
        &safe,
        projection_context("USD", BillingPeriod::Monthly),
    )?;
    ensure_eq!(
        standalone_csv,
        format!("{SAVINGS_CSV_HEADER}{EXPECTED_ROW}")
    );
    Ok(())
}

#[test]
fn stopped_capacity_is_canonical_when_same_subject_observations_disagree()
-> Result<(), Box<dyn Error>> {
    let subject = b"vol-0web05mismatch";
    let mut stopped_evidence = evidence(
        Some(InstanceState::Stopped),
        Some(ClaimState::Released),
        40,
        90,
    )?;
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
            signal: Some(relation(&volume_key(subject)?, STOPPED, stopped_evidence)?),
            evidence: stopped_evidence,
        },
        Observation {
            subject_key: subject,
            resource: volume_key(subject)?,
            check: UNCLAIMED,
            signal: Some(relation(
                &volume_key(subject)?,
                UNCLAIMED,
                unclaimed_evidence,
            )?),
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
        ensure_eq!(assessments.len(), 2);
        let first = assessments.first().ok_or("first assessment missing")?;
        let second = assessments.get(1).ok_or("second assessment missing")?;
        let findings = [
            finding_for_resource(
                first,
                (if first.check == STOPPED {
                    320_u64
                } else {
                    640_u64
                }) * 1_000,
                b"inventory://mismatch",
            )?,
            finding_for_resource(
                second,
                (if second.check == STOPPED {
                    320_u64
                } else {
                    640_u64
                }) * 1_000,
                b"inventory://mismatch",
            )?,
        ];
        let [first_finding, second_finding] = findings;
        let finding_refs = [&first_finding, &second_finding];
        let keys = [first.resource.clone(), second.resource.clone()];
        let view = view_for_batch(&finding_refs, &keys)?;
        let safe = safe_report(&view)?;

        let csv = savings::project_observations_csv(
            &ordered,
            &view,
            &safe,
            projection_context("USD", BillingPeriod::Monthly),
        )?;
        ensure_eq!(csv, format!("{SAVINGS_CSV_HEADER}{expected_row}"));

        for assessment in &assessments {
            let next_csv = savings::project_assessment_csv(
                assessment,
                &view,
                &safe,
                projection_context("USD", BillingPeriod::Monthly),
            )?;
            if assessment.check == STOPPED {
                ensure_eq!(next_csv, format!("{SAVINGS_CSV_HEADER}{expected_row}"));
            } else {
                ensure_eq!(
                    next_csv,
                    format!("{SAVINGS_CSV_HEADER}{expected_unclaimed_row}")
                );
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
        macro_rules! try_property_case {
            ($result:expr) => {
                $result.map_err(|error| TestCaseError::fail(error.to_string()))?
            };
        }
        let mut shared_evidence = try_property_case!(evidence(
            Some(InstanceState::Stopped),
            Some(ClaimState::Released),
            observed_days,
            90,
        ));
        shared_evidence.provisioned_gib = Some(provisioned_gib);
        shared_evidence.priced_gib = Some(provisioned_gib);
        let stopped_resource = try_property_case!(volume_key(subject));
        let stopped = Observation {
            subject_key: subject,
            resource: stopped_resource.clone(),
            check: STOPPED,
            signal: Some(try_property_case!(relation(&stopped_resource, STOPPED, shared_evidence))),
            evidence: shared_evidence,
        };
        let unclaimed_resource = try_property_case!(volume_key(subject));
        let unclaimed = Observation {
            subject_key: subject,
            resource: unclaimed_resource.clone(),
            check: UNCLAIMED,
            signal: Some(try_property_case!(relation(&unclaimed_resource, UNCLAIMED, shared_evidence))),
            evidence: shared_evidence,
        };
        let observations = if reverse_order {
            [unclaimed, stopped]
        } else {
            [stopped, unclaimed]
        };
        let assessments = try_property_case!(assess_observations(&observations));
        prop_assert_eq!(assessments.len(), 2);
        let first = assessments
            .first()
            .ok_or_else(|| TestCaseError::fail("first assessment missing"))?;
        let second = assessments
            .get(1)
            .ok_or_else(|| TestCaseError::fail("second assessment missing"))?;
        let expected_micros = provisioned_gib
            .checked_mul(RATE_MICROS)
            .ok_or_else(|| TestCaseError::fail("expected monthly micros overflow"))?;
        let expected_amount = format!(
            "{}.{:06}",
            expected_micros / 1_000_000,
            expected_micros % 1_000_000,
        );
        let stopped_expected = if observed_days < 31 {
            Outcome::NoMatch(Exclusion::BelowThreshold)
        } else {
            Outcome::Match {
                check: STOPPED,
                observed_days,
                component: Component::Priced { monthly_micros: expected_micros },
            }
        };
        let unclaimed_expected = if observed_days < 31 {
            Outcome::NoMatch(Exclusion::BelowThreshold)
        } else {
            Outcome::Match {
                check: UNCLAIMED,
                observed_days,
                component: Component::Priced { monthly_micros: expected_micros },
            }
        };
        let next_stopped = assessments
            .iter()
            .find(|item| item.check == STOPPED)
            .ok_or_else(|| TestCaseError::fail("stopped assessment missing"))?;
        let next_unclaimed = assessments
            .iter()
            .find(|item| item.check == UNCLAIMED)
            .ok_or_else(|| TestCaseError::fail("unclaimed assessment missing"))?;
        prop_assert_eq!(next_stopped.outcome, stopped_expected);
        prop_assert_eq!(next_unclaimed.outcome, unclaimed_expected);

        let expected_micros_u64 = u64::try_from(expected_micros)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let first_finding = try_property_case!(finding_for(first, expected_micros_u64));
        let second_finding = try_property_case!(finding_for(second, expected_micros_u64));
        let finding_refs = [&first_finding, &second_finding];
        let keys = [first.resource.clone(), second.resource.clone()];
        let view = try_property_case!(view_for_batch(&finding_refs, &keys));
        let safe = try_property_case!(safe_report(&view));
        let csv = try_property_case!(savings::project_observations_csv(
            &observations,
            &view,
            &safe,
            projection_context("USD", BillingPeriod::Monthly),
        ));
        let expected_row_count = if observed_days >= 31 { 1 } else { 0 };
        prop_assert_eq!(csv.matches("123456789012,").count(), expected_row_count);
        let expected_csv = if observed_days < 31 {
            SAVINGS_CSV_HEADER.to_owned()
        } else {
            format!(
                "{SAVINGS_CSV_HEADER}123456789012,{expected_amount},USD,monthly,known\r\n"
            )
        };
        prop_assert_eq!(csv, expected_csv.as_str());

        let mut standalone_outputs = Vec::new();
        for assessment in &assessments {
            standalone_outputs.push(try_property_case!(savings::project_assessment_csv(
                assessment,
                &view,
                &safe,
                projection_context("USD", BillingPeriod::Monthly),
            )));
        }
        let standalone_rows = standalone_outputs.iter()
            .map(|output| output.matches("123456789012,").count())
            .sum::<usize>();
        let expected_standalone_rows = if observed_days < 31 { 0 } else { 2 };
        prop_assert_eq!(standalone_rows, expected_standalone_rows);
        for (assessment, output) in assessments.iter().zip(&standalone_outputs) {
            let expected = if (assessment.check == UNCLAIMED && observed_days >= 31)
                || (assessment.check == STOPPED && observed_days >= 31)
            {
                expected_csv.as_str()
            } else {
                SAVINGS_CSV_HEADER
            };
            prop_assert_eq!(output.as_str(), expected);
        }
        if observed_days >= 31 {
            let unclaimed_candidate = assessments
                .iter()
                .find(|assessment| assessment.check == UNCLAIMED)
                .ok_or_else(|| TestCaseError::fail("unclaimed assessment missing"))?;
            let unclaimed_finding =
                try_property_case!(finding_for(unclaimed_candidate, expected_micros_u64));
            let unclaimed_key = unclaimed_candidate.resource.clone();
            let unclaimed_view =
                try_property_case!(view_for(unclaimed_candidate, &unclaimed_finding, &unclaimed_key));
            let unclaimed_safe = try_property_case!(safe_report(&unclaimed_view));
            let independent_csv = try_property_case!(savings::project_assessment_csv(
                unclaimed_candidate,
                &unclaimed_view,
                &unclaimed_safe,
                projection_context("USD", BillingPeriod::Monthly),
            ));
            prop_assert_eq!(
                independent_csv,
                format!("{SAVINGS_CSV_HEADER}123456789012,{expected_amount},USD,monthly,known\r\n"),
            );
        }
    }
}

#[test]
fn valid_examples_are_isolated_and_duplicate_evidence_is_idempotent() -> Result<(), Box<dyn Error>>
{
    for case in cases()? {
        let other = sibling(case.check);
        let assessments = assess_observations(&[
            observation(&case, case.check, case.valid)?,
            observation(&case, case.check, case.valid)?,
            observation(&case, other, case.valid)?,
        ])?;
        ensure_eq!(assessments.len(), 2, "one item per scoped resource and ID");
        let own = assessments.first().ok_or("own assessment missing")?;
        let resolved_other = assessments.get(1).ok_or("other assessment missing")?;
        let expected_rule_id = match case.check {
            STOPPED => "ebs.stopped_instance_retention",
            UNCLAIMED => "ebs.unclaimed_kubernetes_disk",
        };
        ensure_eq!(own.rule_id(), expected_rule_id);
        ensure_eq!(own.evidence, case.valid);
        assert_priced(own)?;
        ensure!(matches!(resolved_other.outcome, Outcome::NotAssessed(_)));
        ensure_eq!(resolved_other.remediation(), None);
        ensure_eq!(publish(own)?, format!("{SAVINGS_CSV_HEADER}{EXPECTED_ROW}"));
        assert_header_only(&publish(resolved_other)?)?;
    }
    Ok(())
}

#[test]
fn exact_threshold_either_side_and_duplicates_are_stable() -> Result<(), Box<dyn Error>> {
    for case in cases()? {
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
            ensure_eq!(assessments.len(), 1);
            let assessment = assessments.first().ok_or("assessment missing")?;
            if matches {
                assert_priced(assessment)?;
                ensure_eq!(
                    publish(assessment)?,
                    format!("{SAVINGS_CSV_HEADER}{EXPECTED_ROW}")
                );
            } else {
                ensure_eq!(
                    assessment.outcome,
                    Outcome::NoMatch(Exclusion::BelowThreshold)
                );
                ensure_eq!(assessment.remediation(), None);
                assert_header_only(&publish(assessment)?)?;
            }
        }
    }
    Ok(())
}

#[test]
fn adverse_then_recovery_never_republishes_a_stale_amount() -> Result<(), Box<dyn Error>> {
    for case in cases()? {
        let missing_signal = match case.check {
            STOPPED => Evidence {
                instance_state: None,
                ..case.valid
            },
            UNCLAIMED => Evidence {
                claim_state: None,
                ..case.valid
            },
        };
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
        ensure!(matches!(
            rejected_currency.outcome,
            Outcome::Match {
                component: Component::Unpriced(Unpriced::UnsupportedCurrency),
                ..
            }
        ));
        assert_header_only(&publish(&rejected_currency)?)?;
        for (evidence, unknown) in adverse {
            let accepted = one(&case, case.valid)?;
            ensure_eq!(
                publish(&accepted)?,
                format!("{SAVINGS_CSV_HEADER}{EXPECTED_ROW}")
            );
            let rejected = one(&case, evidence)?;
            ensure_eq!(rejected.check, case.check);
            ensure_eq!(rejected.outcome, Outcome::NotAssessed(unknown));
            ensure_eq!(rejected.remediation(), None);
            assert_header_only(&publish(&rejected)?)?;
            let recovered = one(&case, case.valid)?;
            assert_priced(&recovered)?;
            ensure_eq!(
                publish(&recovered)?,
                format!("{SAVINGS_CSV_HEADER}{EXPECTED_ROW}")
            );
        }
    }
    Ok(())
}

#[test]
fn active_counterexample_is_rejected_after_a_valid_case() -> Result<(), Box<dyn Error>> {
    for case in cases()? {
        let accepted = one(&case, case.valid)?;
        ensure_eq!(
            publish(&accepted)?,
            format!("{SAVINGS_CSV_HEADER}{EXPECTED_ROW}")
        );
        let rejected = one(&case, case.active)?;
        ensure_eq!(
            rejected.outcome,
            Outcome::NoMatch(Exclusion::ActiveCounterexample)
        );
        ensure_eq!(rejected.remediation(), None);
        assert_header_only(&publish(&rejected)?)?;
        let recovered = one(&case, case.valid)?;
        assert_priced(&recovered)?;
        ensure_eq!(
            publish(&recovered)?,
            format!("{SAVINGS_CSV_HEADER}{EXPECTED_ROW}")
        );
    }
    Ok(())
}

#[test]
fn protection_and_retention_block_guidance_for_both_ids() -> Result<(), Box<dyn Error>> {
    for case in cases()? {
        for (protected, retained, exclusion) in [
            (true, false, Exclusion::Protected),
            (false, true, Exclusion::Retained),
        ] {
            let mut evidence = case.valid;
            evidence.protected = protected;
            evidence.retained = retained;
            let assessment = one(&case, evidence)?;
            ensure_eq!(assessment.outcome, Outcome::NoMatch(exclusion));
            ensure_eq!(assessment.remediation(), None);

            let key = volume_key(assessment.subject_key)?;
            let no_finding = view_for_findings(&assessment, &[], &key)?;
            assert_header_only(&project(&assessment, &no_finding)?)?;

            let recovered = one(&case, case.valid)?;
            assert_priced(&recovered)?;
            ensure_eq!(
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
    for case in cases()? {
        let mut evidence = case.valid;
        evidence.monthly_rate = None;
        let assessment = one(&case, evidence)?;
        ensure_eq!(
            assessment.outcome,
            Outcome::Match {
                check: case.check,
                observed_days: case.threshold,
                component: Component::Unpriced(Unpriced::MissingRate),
            }
        );
        ensure!(assessment.remediation().is_some());
        assert_header_only(&publish(&assessment)?)?;
    }
    Ok(())
}

#[test]
fn ambiguous_current_identities_reject_both_orders_and_recover_cleanly()
-> Result<(), Box<dyn Error>> {
    for case in cases()? {
        let assessment = one(&case, case.valid)?;
        let key = assessment.resource.clone();
        let first = finding_with_reference(&assessment, EXPECTED_MICROS_U64, [5; 32])?;
        let second = finding_with_reference(&assessment, EXPECTED_MICROS_U64, [6; 32])?;
        for findings in [[&first, &second], [&second, &first]] {
            let view = view_for_findings(&assessment, &findings, &key)?;
            ensure_eq!(
                savings::current_finding(
                    view.sections(),
                    &savings::FindingIdentity {
                        subject_key: assessment.subject_key,
                        resource: &assessment.resource,
                        check: assessment.check,
                    },
                    &projection_context("USD", BillingPeriod::Monthly),
                ),
                Err(ProjectionError::IdentityNotBound)
            );
            let safe = safe_report(&view)?;
            ensure!(matches!(
                savings::project_assessment_csv(
                    &assessment,
                    &view,
                    &safe,
                    projection_context("USD", BillingPeriod::Monthly),
                ),
                Err(savings::AssessmentProjectionError::Projection(
                    ProjectionError::IdentityNotBound
                ))
            ));
        }
        let recovered = view_for(&assessment, &first, &key)?;
        ensure_eq!(
            project(&assessment, &recovered)?,
            format!("{SAVINGS_CSV_HEADER}{EXPECTED_ROW}")
        );
    }
    Ok(())
}

#[test]
fn conflicting_duplicates_reject_the_whole_batch() -> Result<(), Box<dyn Error>> {
    for case in cases()? {
        let mut conflicting = case.valid;
        conflicting.provisioned_gib = Some(PROVISIONED_GIB + 1);
        ensure_eq!(
            assess_observations(&[
                observation(&case, case.check, case.valid)?,
                observation(&case, case.check, conflicting)?,
            ]),
            Err(AssessmentError::ConflictingEvidence)
        );
        let recovered = one(&case, case.valid)?;
        ensure_eq!(
            publish(&recovered)?,
            format!("{SAVINGS_CSV_HEADER}{EXPECTED_ROW}")
        );
    }
    Ok(())
}

#[test]
fn batch_observations_reach_csv_for_both_ids_once_per_subject() -> Result<(), Box<dyn Error>> {
    let [stopped, unclaimed] = cases()?;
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
        projection_context("USD", BillingPeriod::Monthly),
    )?;
    ensure_eq!(csv.matches(EXPECTED_ROW).count(), 2);
    ensure_eq!(csv.matches(SAVINGS_CSV_HEADER).count(), 1);
    Ok(())
}

#[test]
fn monthly_rate_rejects_annual_projection_then_recovers() -> Result<(), Box<dyn Error>> {
    let [case, _] = cases()?;
    let assessment = one(&case, case.valid)?;
    let key = volume_key(assessment.subject_key)?;
    let finding = finding_for(&assessment, EXPECTED_MICROS_U64)?;
    let view = view_for(&assessment, &finding, &key)?;
    let safe = safe_report(&view)?;
    let observations = [observation(&case, case.check, case.valid)?];
    ensure!(matches!(
        savings::project_observations_csv(
            &observations,
            &view,
            &safe,
            projection_context("USD", BillingPeriod::Annual),
        ),
        Err(savings::AssessmentProjectionError::Projection(
            ProjectionError::BillingPeriodMismatch
        ))
    ));
    ensure_eq!(
        savings::project_observations_csv(
            &observations,
            &view,
            &safe,
            projection_context("USD", BillingPeriod::Monthly),
        )?,
        format!("{SAVINGS_CSV_HEADER}{EXPECTED_ROW}")
    );
    Ok(())
}

#[test]
fn batch_adverse_observation_clears_csv_then_fresh_batch_recovers() -> Result<(), Box<dyn Error>> {
    let [case, _] = cases()?;
    let key = case.resource.clone();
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
            projection_context("USD", BillingPeriod::Monthly),
        )
    };
    ensure_eq!(
        project_batch(&valid)?,
        format!("{SAVINGS_CSV_HEADER}{EXPECTED_ROW}")
    );
    ensure_eq!(project_batch(&adverse)?, SAVINGS_CSV_HEADER);
    ensure_eq!(
        project_batch(&valid)?,
        format!("{SAVINGS_CSV_HEADER}{EXPECTED_ROW}")
    );
    Ok(())
}

#[test]
fn non_usd_rate_evidence_and_labels_reject_then_recover() -> Result<(), Box<dyn Error>> {
    for case in cases()? {
        let assessment = one(&case, case.valid)?;
        let key = volume_key(assessment.subject_key)?;
        let finding = finding_for(&assessment, EXPECTED_MICROS_U64)?;
        let view = view_for(&assessment, &finding, &key)?;
        let safe = safe_report(&view)?;
        ensure!(matches!(
            savings::project_assessment_csv(
                &assessment,
                &view,
                &safe,
                projection_context("EUR", BillingPeriod::Monthly),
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
            unsupported.monthly_rate = match currency {
                Some(present_currency) => Some(monthly_rate(present_currency)?),
                None => None,
            };
            let unpriced = one(&case, unsupported)?;
            ensure_eq!(
                unpriced.outcome,
                Outcome::Match {
                    check: case.check,
                    observed_days: case.threshold,
                    component: Component::Unpriced(reason),
                }
            );
            ensure_eq!(
                savings::project_assessment_csv(
                    &unpriced,
                    &view,
                    &safe,
                    projection_context("USD", BillingPeriod::Monthly),
                )?,
                SAVINGS_CSV_HEADER
            );
        }
        ensure_eq!(
            project(&assessment, &view)?,
            format!("{SAVINGS_CSV_HEADER}{EXPECTED_ROW}")
        );
    }
    Ok(())
}
