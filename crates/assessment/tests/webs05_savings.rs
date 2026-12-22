use std::error::Error;

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use inventory_assessment::evidence::view::{
    AssessmentView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput,
    SectionStatus, ViewBuilder,
};
use inventory_assessment::prices::p01::Currency;
use inventory_assessment::prices::p02::{PriceInstant, ingest_offer_file};
use inventory_assessment::prices::rate::{RateQuery, resolve_rate};
use inventory_assessment::report::csv::savings::{
    BillingPeriod, SAVINGS_CSV_HEADER, SavingsRecommendationInput, UNKNOWN_SAVINGS_COVERAGE,
    encode_savings_csv,
};
use inventory_assessment::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
use inventory_assessment::waste::webs05::savings;
use inventory_assessment::waste::webs05::savings::{
    Assessment, AssessmentError, Observation, ProjectionError, assess_observations,
    priced_monthly_micros, savings_amount_text,
};
use inventory_assessment::waste::webs05::{
    AttachmentObservation, BoundSignal, ClaimObservation, MonthlyRateEvidence,
};
use inventory_assessment::waste::webs05::{
    CheckId, ClaimState, Component, Evidence, Exclusion, InstanceState, Outcome, ResourceKind,
    Unknown, Unpriced, VolumeApiName,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_fleet_core::Partition;

const STOPPED: CheckId = CheckId::StoppedInstanceRetention;
const UNCLAIMED: CheckId = CheckId::UnclaimedKubernetesDisk;
const RULE_VERSION: &[u8] = b"1";
const USD_MICROS_PER_GIB_MONTH: i128 = 8_000;
const PROVISIONED_GIB: i128 = 40;
const MONTHLY_MICROS: i128 = PROVISIONED_GIB * USD_MICROS_PER_GIB_MONTH;
const MONTHLY_MICROS_U64: u64 = 320_000;
const EXPECTED_AMOUNT_TEXT: &str = "0.320000";
const EXPECTED_CSV_ROW: &str = "123456789012,0.320000,USD,monthly,known\r\n";
const SUBJECT_KEY: &[u8] = b"vol-0web05e2e";
const OBSERVED_AT_MS: u64 = 1_735_689_600_000;
const PERIOD: u64 = 90;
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

fn projection_context(
    currency: &str,
    billing_period: BillingPeriod,
) -> savings::ProjectionContext<'_> {
    savings::ProjectionContext {
        section_id: "webs05-savings",
        rule_version: RULE_VERSION,
        period: PERIOD,
        currency,
        billing_period,
    }
}

fn finding_identity(key: &ResourceKey, check: CheckId) -> savings::FindingIdentity<'_> {
    savings::FindingIdentity {
        subject_key: SUBJECT_KEY,
        resource: key,
        check,
    }
}

fn classify(check: CheckId, evidence: Evidence) -> Result<Outcome, Box<dyn Error>> {
    let resource = volume_key()?;
    let reference = EvidenceReference::from_bytes([5; 32]);
    let signal = match check {
        STOPPED => {
            let instance = ResourceKey {
                account: resource.account.clone(),
                region: resource.region.clone(),
                kind: Kind::parse("AWS::EC2::Instance")?,
                id: ResourceId::parse("i-webs05-test")?,
            };
            BoundSignal::attachment(
                &resource,
                resource.id.as_str(),
                &instance,
                reference,
                AttachmentObservation {
                    state: evidence.instance_state,
                    observation_window_days: evidence.observation_window_days,
                    observed_days: evidence.observed_days,
                    dependency_scope_complete: evidence.dependency_scope_complete,
                },
            )?
        }
        UNCLAIMED => BoundSignal::claim(
            &resource,
            resource.id.as_str(),
            "fixture-cluster",
            "fixture-namespace",
            "fixture-pvc-uid",
            reference,
            ClaimObservation {
                state: evidence.claim_state,
                observation_window_days: evidence.observation_window_days,
                observed_days: evidence.observed_days,
                dependency_scope_complete: evidence.dependency_scope_complete,
            },
        )?,
    };
    let observations = [Observation {
        subject_key: SUBJECT_KEY,
        resource,
        check,
        signal,
        evidence,
    }];
    Ok(assess_observations(&observations)?
        .into_iter()
        .next()
        .ok_or("checked assessment missing")?
        .outcome)
}

fn monthly_rate(currency: Currency) -> Result<MonthlyRateEvidence, Box<dyn Error>> {
    let region = Region::parse("us-east-1")?;
    let offer = serde_json::json!({
        "formatVersion": "v1.0",
        "publicationDate": "2026-01-15T00:00:00Z",
        "products": {"WEB-S05": {"sku": "WEB-S05", "productFamily": "Storage", "attributes": {"regionCode": "us-east-1", "servicecode": "AmazonEC2", "volumeApiName": "gp3", "usagetype": "EBS:VolumeUsage.gp3"}}},
        "terms": {"OnDemand": {"WEB-S05": {"WEB-S05.TERM": {
            "sku": "WEB-S05", "offerTermCode": "TERM", "effectiveDate": "2025-01-01T00:00:00Z",
            "termAttributes": {}, "priceDimensions": {"WEB-S05.TERM.RATE": {
                "rateCode": "WEB-S05.TERM.RATE", "description": "monthly storage fixture",
                "unit": "GB-Mo", "beginRange": "0", "endRange": "Inf", "appliesTo": [],
                "pricePerUnit": {"USD": "0.008", "EUR": "0.008"}
            }}
        }}}}
    });
    let bytes = serde_json::to_vec(&offer)?;
    let index = ingest_offer_file(Partition::Aws, region.clone(), &bytes)?;
    let at = PriceInstant::parse("2025-06-01T00:00:00Z")?;
    let resolved = resolve_rate(
        &index,
        RateQuery {
            region: &region,
            sku: "WEB-S05",
            dimensions: &[
                ("regionCode", "us-east-1"),
                ("servicecode", "AmazonEC2"),
                ("volumeApiName", "gp3"),
                ("usagetype", "EBS:VolumeUsage.gp3"),
            ],
            term_type: "OnDemand",
            dimension_code: "WEB-S05.TERM.RATE",
            currency,
            at,
            tier: 0,
        },
    )
    .map_err(|error| std::io::Error::other(format!("rate resolution failed: {error:?}")))?;
    Ok(
        MonthlyRateEvidence::from_resolved(resolved, &region, at, "WEB-S05", VolumeApiName::Gp3)
            .ok_or_else(|| {
                std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "resolved rate could not be converted to monthly evidence",
                )
            })?,
    )
}

fn volume_evidence(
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

fn finding_for(source: &[u8], usd_micros: u64) -> Result<Finding, Box<dyn Error>> {
    finding_for_check(STOPPED, source, usd_micros)
}

fn finding_for_check(
    check: CheckId,
    source: &[u8],
    usd_micros: u64,
) -> Result<Finding, Box<dyn Error>> {
    let mut scope = Vec::new();
    scope.try_reserve_exact(16usize)?;
    scope.extend_from_slice(b"aws/123456789012");
    let envelope = Envelope::new(
        EvidenceContext::known(Eligibility::Eligible, &scope)?,
        CoverageClass::Fresh,
        ReasonCode::None,
        OBSERVED_AT_MS,
        1000,
        AmountBasis::Gross { usd_micros },
    )?;
    Ok(Finding::new(
        check.as_str().as_bytes(),
        RULE_VERSION,
        SUBJECT_KEY,
        source,
        EvidenceReference::from_bytes([5; 32]),
        PERIOD,
        envelope,
    )?)
}

fn view_for<'a>(
    finding: &'a Finding,
    key: &'a ResourceKey,
    source: &'a [u8],
    status: SectionStatus,
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let coverage = [ResourceCoverageEvidence::new(
        key,
        Eligibility::Eligible,
        true,
        source,
    )];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "webs05-savings",
        status,
        findings: &[finding],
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
        source_links: &[(key, source)],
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

fn volume_key() -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::EC2::Volume")?,
        id: ResourceId::parse(std::str::from_utf8(SUBJECT_KEY)?)?,
    })
}

fn assessed_priced<'a>(
    view: &'a AssessmentView<'_>,
    outcome: Outcome,
) -> Result<Assessment<'a>, Box<dyn Error>> {
    let finding = view.findings().next().ok_or("view has no finding")?;
    let resource = finding.resource().clone();
    let source_reference = finding.finding().selected_provenance().evidence_reference();
    let (evidence, signal) = match outcome {
        Outcome::Match {
            check: STOPPED,
            observed_days,
            ..
        } => {
            let evidence = valid_stopped_evidence(observed_days)?;
            let instance = ResourceKey {
                account: resource.account.clone(),
                region: resource.region.clone(),
                kind: Kind::parse("AWS::EC2::Instance")?,
                id: ResourceId::parse("i-webs05-test")?,
            };
            let signal = BoundSignal::attachment(
                &resource,
                resource.id.as_str(),
                &instance,
                source_reference,
                AttachmentObservation {
                    state: Some(InstanceState::Stopped),
                    observation_window_days: Some(90),
                    observed_days: Some(observed_days),
                    dependency_scope_complete: Some(true),
                },
            )?;
            (evidence, signal)
        }
        Outcome::Match {
            check: UNCLAIMED,
            observed_days,
            ..
        } => {
            let evidence = valid_unclaimed_evidence(observed_days)?;
            let signal = BoundSignal::claim(
                &resource,
                resource.id.as_str(),
                "fixture-cluster",
                "fixture-namespace",
                "fixture-pvc-uid",
                source_reference,
                ClaimObservation {
                    state: Some(ClaimState::Released),
                    observation_window_days: Some(30),
                    observed_days: Some(observed_days),
                    dependency_scope_complete: Some(true),
                },
            )?;
            (evidence, signal)
        }
        _ => return Err("expected a priced policy match".into()),
    };
    let subject_key = finding.finding().subject_key();
    let observations = [Observation {
        subject_key,
        resource,
        check: match outcome {
            Outcome::Match { check, .. } => check,
            _ => return Err("expected a priced policy match".into()),
        },
        signal,
        evidence,
    }];
    let assessment = assess_observations(&observations)?
        .into_iter()
        .next()
        .ok_or("checked assessment missing")?;
    ensure_eq!(assessment.outcome, outcome);
    Ok(assessment)
}

fn project_priced(view: &AssessmentView<'_>, outcome: Outcome) -> Result<String, Box<dyn Error>> {
    let assessment = assessed_priced(view, outcome)?;
    let safe = safe_report(view)?;
    savings::project_assessment_csv(
        &assessment,
        view,
        &safe,
        projection_context("USD", BillingPeriod::Monthly),
    )
    .map_err(Into::into)
}

fn priced_amount(outcome: Outcome) -> Result<String, Box<dyn Error>> {
    let micros = priced_monthly_micros(outcome).ok_or("expected a priced match")?;
    Ok(savings_amount_text(micros).ok_or("priced micros not exactly representable")?)
}

fn valid_stopped_evidence(observed_days: i128) -> Result<Evidence, Box<dyn Error>> {
    volume_evidence(Some(InstanceState::Stopped), None, observed_days, 90)
}

fn valid_unclaimed_evidence(observed_days: i128) -> Result<Evidence, Box<dyn Error>> {
    volume_evidence(None, Some(ClaimState::Released), observed_days, 30)
}

#[test]
fn micros_render_as_exact_usd_decimals() -> Result<(), Box<dyn Error>> {
    let monthly = savings_amount_text(MONTHLY_MICROS);
    let million = savings_amount_text(1_000_000);
    let one = savings_amount_text(1);
    let one_and_half = savings_amount_text(1_500_000);
    let fractional = savings_amount_text(1_500_001);
    let above_expected = savings_amount_text(320_001);
    ensure_eq!(monthly.as_deref(), Some("0.320000"));
    ensure_eq!(million.as_deref(), Some("1.000000"));
    ensure_eq!(one.as_deref(), Some("0.000001"));
    ensure_eq!(one_and_half.as_deref(), Some("1.500000"));
    ensure_eq!(savings_amount_text(0), None);
    ensure_eq!(savings_amount_text(-1), None);
    ensure_eq!(fractional.as_deref(), Some("1.500001"));
    ensure_eq!(above_expected.as_deref(), Some("0.320001"));
    ensure_eq!(
        priced_monthly_micros(Outcome::Match {
            check: STOPPED,
            observed_days: 30,
            component: Component::Priced { monthly_micros: 0 },
        }),
        None
    );
    Ok(())
}

#[test]
fn valid_match_projects_exact_proven_savings() -> Result<(), Box<dyn Error>> {
    let outcome = classify(STOPPED, valid_stopped_evidence(30)?)?;
    ensure_eq!(
        outcome,
        Outcome::Match {
            check: STOPPED,
            observed_days: 30,
            component: Component::Priced {
                monthly_micros: MONTHLY_MICROS
            },
        }
    );
    ensure_eq!(priced_amount(outcome)?, EXPECTED_AMOUNT_TEXT);
    let key = volume_key()?;
    let finding = finding_for(b"cur://webs05-success", MONTHLY_MICROS_U64)?;
    let view = view_for(
        &finding,
        &key,
        b"cur://webs05-success",
        SectionStatus::Complete,
    )?;
    let csv = project_priced(&view, outcome)?;
    ensure_eq!(csv, format!("{SAVINGS_CSV_HEADER}{EXPECTED_CSV_ROW}"));
    let view_finding = view.findings().next().ok_or("view has no finding")?;
    ensure_eq!(view_finding.finding().period(), PERIOD);
    Ok(())
}

#[test]
fn released_claim_prices_only_the_unclaimed_id() -> Result<(), Box<dyn Error>> {
    let outcome = classify(UNCLAIMED, valid_unclaimed_evidence(14)?)?;
    ensure!(matches!(
        outcome,
        Outcome::Match {
            check: CheckId::UnclaimedKubernetesDisk,
            component: Component::Priced { .. },
            ..
        }
    ));
    let key = volume_key()?;
    let finding = finding_for_check(UNCLAIMED, b"cur://webs05-unclaimed", MONTHLY_MICROS_U64)?;
    let view = view_for(
        &finding,
        &key,
        b"cur://webs05-unclaimed",
        SectionStatus::Complete,
    )?;
    let csv = project_priced(&view, outcome)?;
    ensure_eq!(csv, format!("{SAVINGS_CSV_HEADER}{EXPECTED_CSV_ROW}"));
    Ok(())
}

#[test]
fn adverse_unknown_projects_no_amount() -> Result<(), Box<dyn Error>> {
    let mut adverse = valid_stopped_evidence(30)?;
    adverse.dependency_scope_complete = None;
    let outcome = classify(STOPPED, adverse)?;
    ensure_eq!(
        outcome,
        Outcome::NotAssessed(Unknown::MissingDependencyScope)
    );
    let key = volume_key()?;
    let finding = finding_for(b"cur://webs05-adverse", 0)?;
    let view = view_for(
        &finding,
        &key,
        b"cur://webs05-adverse",
        SectionStatus::Partial,
    )?;
    let view_finding = view.findings().next().ok_or("view has no finding")?;
    ensure_eq!(
        savings::recommendation(
            view_finding,
            outcome,
            EXPECTED_AMOUNT_TEXT,
            "USD",
            BillingPeriod::Monthly,
        ),
        Ok(None)
    );
    let safe = safe_report(&view)?;
    let csv = encode_savings_csv(&view, &safe, &[])?;
    ensure_eq!(csv, SAVINGS_CSV_HEADER);
    ensure!(!csv.contains(EXPECTED_AMOUNT_TEXT));
    ensure!(!csv.contains(",0,"));
    Ok(())
}

#[test]
fn unpriced_match_yields_no_recommendation_even_with_amount_text() -> Result<(), Box<dyn Error>> {
    let mut unpriced = valid_stopped_evidence(40)?;
    unpriced.monthly_rate = None;
    let outcome = classify(STOPPED, unpriced)?;
    ensure_eq!(
        outcome,
        Outcome::Match {
            check: STOPPED,
            observed_days: 40,
            component: Component::Unpriced(Unpriced::MissingRate),
        }
    );
    let key = volume_key()?;
    let finding = finding_for(b"cur://webs05-unpriced", 0)?;
    let view = view_for(
        &finding,
        &key,
        b"cur://webs05-unpriced",
        SectionStatus::Partial,
    )?;
    let view_finding = view.findings().next().ok_or("view has no finding")?;
    ensure_eq!(
        savings::recommendation(
            view_finding,
            outcome,
            EXPECTED_AMOUNT_TEXT,
            "USD",
            BillingPeriod::Monthly,
        ),
        Ok(None)
    );
    let unknown_recommendation =
        SavingsRecommendationInput::new(view_finding, None, "USD", BillingPeriod::Monthly)?;
    let safe = safe_report(&view)?;
    let csv = encode_savings_csv(&view, &safe, &[unknown_recommendation])?;
    ensure_eq!(
        csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );
    ensure!(!csv.contains(",0,"));
    Ok(())
}

#[test]
fn near_miss_is_rejected_never_projected() -> Result<(), Box<dyn Error>> {
    ensure_eq!(
        classify(STOPPED, valid_stopped_evidence(29)?)?,
        Outcome::NoMatch(Exclusion::BelowThreshold)
    );
    ensure_eq!(
        classify(UNCLAIMED, valid_unclaimed_evidence(13)?)?,
        Outcome::NoMatch(Exclusion::BelowThreshold)
    );
    Ok(())
}

#[test]
fn valid_adverse_recovery_never_republishes_a_stale_amount() -> Result<(), Box<dyn Error>> {
    let key = volume_key()?;
    let valid = valid_stopped_evidence(30)?;
    let first = classify(STOPPED, valid)?;
    let finding = finding_for(b"cur://webs05-recovery", MONTHLY_MICROS_U64)?;
    let view = view_for(
        &finding,
        &key,
        b"cur://webs05-recovery",
        SectionStatus::Complete,
    )?;
    let valid_csv = project_priced(&view, first)?;
    ensure_eq!(valid_csv, format!("{SAVINGS_CSV_HEADER}{EXPECTED_CSV_ROW}"));

    let mut adverse = valid;
    adverse.dependency_scope_complete = None;
    let adverse_outcome = classify(STOPPED, adverse)?;
    ensure_eq!(
        adverse_outcome,
        Outcome::NotAssessed(Unknown::MissingDependencyScope)
    );
    let adverse_finding = finding_for(b"cur://webs05-recovery-adverse", 0)?;
    let adverse_view = view_for(
        &adverse_finding,
        &key,
        b"cur://webs05-recovery-adverse",
        SectionStatus::Partial,
    )?;
    let adverse_view_finding = adverse_view.findings().next().ok_or("no finding")?;
    ensure_eq!(
        savings::recommendation(
            adverse_view_finding,
            adverse_outcome,
            EXPECTED_AMOUNT_TEXT,
            "USD",
            BillingPeriod::Monthly,
        ),
        Ok(None)
    );
    let adverse_csv = encode_savings_csv(&adverse_view, &safe_report(&adverse_view)?, &[])?;
    ensure_eq!(adverse_csv, SAVINGS_CSV_HEADER);
    ensure!(!adverse_csv.contains(EXPECTED_AMOUNT_TEXT));

    let recovered = valid_stopped_evidence(30)?;
    let recovery_outcome = classify(STOPPED, recovered)?;
    let recovery_finding = finding_for(b"cur://webs05-recovery-restored", MONTHLY_MICROS_U64)?;
    let recovery_view = view_for(
        &recovery_finding,
        &key,
        b"cur://webs05-recovery-restored",
        SectionStatus::Complete,
    )?;
    let recovery_csv = project_priced(&recovery_view, recovery_outcome)?;
    ensure_eq!(
        recovery_csv,
        format!("{SAVINGS_CSV_HEADER}{EXPECTED_CSV_ROW}")
    );
    Ok(())
}

#[test]
fn active_counterexample_is_rejected_never_projected() -> Result<(), Box<dyn Error>> {
    let mut running = valid_stopped_evidence(30)?;
    running.instance_state = Some(InstanceState::Running);
    let running_outcome = classify(STOPPED, running)?;
    ensure_eq!(
        running_outcome,
        Outcome::NoMatch(Exclusion::ActiveCounterexample)
    );
    let key = volume_key()?;
    let finding = finding_for(b"cur://webs05-running", 0)?;
    let view = view_for(
        &finding,
        &key,
        b"cur://webs05-running",
        SectionStatus::Partial,
    )?;
    let view_finding = view.findings().next().ok_or("no finding")?;
    ensure_eq!(
        savings::recommendation(
            view_finding,
            running_outcome,
            EXPECTED_AMOUNT_TEXT,
            "USD",
            BillingPeriod::Monthly,
        ),
        Ok(None)
    );
    let mut bound = valid_unclaimed_evidence(20)?;
    bound.claim_state = Some(ClaimState::Bound);
    ensure_eq!(
        classify(UNCLAIMED, bound)?,
        Outcome::NoMatch(Exclusion::ActiveCounterexample)
    );
    Ok(())
}

#[test]
fn protected_and_retained_states_are_excluded_from_projection() -> Result<(), Box<dyn Error>> {
    let mut protected = valid_stopped_evidence(30)?;
    protected.protected = true;
    ensure_eq!(
        classify(STOPPED, protected)?,
        Outcome::NoMatch(Exclusion::Protected)
    );
    let mut retained = valid_unclaimed_evidence(20)?;
    retained.retained = true;
    ensure_eq!(
        classify(UNCLAIMED, retained)?,
        Outcome::NoMatch(Exclusion::Retained)
    );
    Ok(())
}

#[test]
fn missing_priced_quantity_is_explicitly_unpriced() -> Result<(), Box<dyn Error>> {
    let mut unpriced = valid_stopped_evidence(40)?;
    unpriced.priced_gib = None;
    ensure!(matches!(
        classify(STOPPED, unpriced)?,
        Outcome::Match {
            component: Component::Unpriced(Unpriced::MissingQuantity),
            ..
        }
    ));
    let mut mismatch = valid_stopped_evidence(30)?;
    mismatch.priced_gib = Some(PROVISIONED_GIB - 1);
    ensure!(matches!(
        classify(STOPPED, mismatch)?,
        Outcome::Match {
            component: Component::Unpriced(Unpriced::QuantityMismatch),
            ..
        }
    ));
    Ok(())
}

#[test]
fn overflow_fail_closed_never_enters_the_projection() -> Result<(), Box<dyn Error>> {
    let base = valid_stopped_evidence(30)?;
    let overflowing = Evidence {
        provisioned_gib: Some(i128::MAX),
        priced_gib: Some(i128::MAX),
        monthly_rate: Some(monthly_rate(Currency::USD)?),
        ..base
    };
    ensure_eq!(
        classify(STOPPED, overflowing)?,
        Outcome::NotAssessed(Unknown::ArithmeticOverflow)
    );
    Ok(())
}

#[test]
fn projection_binds_the_real_view_finding_provenance() -> Result<(), Box<dyn Error>> {
    let key = volume_key()?;
    let outcome = classify(STOPPED, valid_stopped_evidence(30)?)?;
    let finding = finding_for(b"cur://webs05-binding", MONTHLY_MICROS_U64)?;
    let view = view_for(
        &finding,
        &key,
        b"cur://webs05-binding",
        SectionStatus::Complete,
    )?;
    let assessment = assessed_priced(&view, outcome)?;
    let safe = safe_report(&view)?;
    ensure_eq!(
        savings::project_assessment_csv(
            &assessment,
            &view,
            &safe,
            projection_context("USD", BillingPeriod::Monthly),
        )?,
        format!("{SAVINGS_CSV_HEADER}{EXPECTED_CSV_ROW}")
    );
    Ok(())
}

#[test]
fn invalid_currency_fails_closed() -> Result<(), Box<dyn Error>> {
    let key = volume_key()?;
    let finding = finding_for(b"cur://webs05-invalid", MONTHLY_MICROS_U64)?;
    let view = view_for(
        &finding,
        &key,
        b"cur://webs05-invalid",
        SectionStatus::Complete,
    )?;
    let view_finding = view.findings().next().ok_or("no finding")?;
    ensure_eq!(
        savings::recommendation(
            view_finding,
            Outcome::NoMatch(Exclusion::BelowThreshold),
            EXPECTED_AMOUNT_TEXT,
            "USD",
            BillingPeriod::Monthly,
        ),
        Ok(None)
    );
    ensure_eq!(
        savings::recommendation(
            view_finding,
            Outcome::Match {
                check: STOPPED,
                observed_days: 30,
                component: Component::Priced {
                    monthly_micros: MONTHLY_MICROS,
                },
            },
            EXPECTED_AMOUNT_TEXT,
            "US",
            BillingPeriod::Monthly,
        ),
        Err(ProjectionError::RelationEvidenceMismatch)
    );
    Ok(())
}

#[test]
fn current_recommendation_rejects_mispricing() -> Result<(), Box<dyn Error>> {
    let key = volume_key()?;
    let finding = finding_for(b"cur://webs05-misprice-current", MONTHLY_MICROS_U64)?;
    let view = view_for(
        &finding,
        &key,
        b"cur://webs05-misprice-current",
        SectionStatus::Complete,
    )?;
    let outcome = classify(STOPPED, valid_stopped_evidence(30)?)?;
    ensure!(matches!(
        outcome,
        Outcome::Match {
            component: Component::Priced { .. },
            ..
        }
    ));
    let assessment = assessed_priced(&view, outcome)?;
    let inflated = Outcome::Match {
        check: STOPPED,
        observed_days: 30,
        component: Component::Priced {
            monthly_micros: MONTHLY_MICROS * 10,
        },
    };
    ensure_eq!(
        savings::current_recommendation(
            view.sections(),
            inflated,
            EXPECTED_AMOUNT_TEXT,
            finding_identity(&key, STOPPED),
            projection_context("USD", BillingPeriod::Monthly),
        ),
        Err(ProjectionError::RelationEvidenceMismatch)
    );
    ensure_eq!(
        savings::current_recommendation(
            view.sections(),
            outcome,
            EXPECTED_AMOUNT_TEXT,
            finding_identity(&key, STOPPED),
            projection_context("USD", BillingPeriod::Monthly),
        ),
        Err(ProjectionError::RelationEvidenceMismatch)
    );
    let safe = safe_report(&view)?;
    ensure_eq!(
        savings::project_assessment_csv(
            &assessment,
            &view,
            &safe,
            projection_context("USD", BillingPeriod::Monthly),
        )?,
        format!("{SAVINGS_CSV_HEADER}{EXPECTED_CSV_ROW}")
    );
    Ok(())
}

#[test]
fn overt_mispricing_is_rejected() -> Result<(), Box<dyn Error>> {
    let key = volume_key()?;
    let finding = finding_for(b"cur://webs05-misprice", MONTHLY_MICROS_U64)?;
    let view = view_for(
        &finding,
        &key,
        b"cur://webs05-misprice",
        SectionStatus::Complete,
    )?;
    let view_finding = view.findings().next().ok_or("no finding")?;
    let inflated = Outcome::Match {
        check: STOPPED,
        observed_days: 30,
        component: Component::Priced {
            monthly_micros: MONTHLY_MICROS * 10,
        },
    };
    ensure_eq!(
        savings::recommendation(
            view_finding,
            inflated,
            EXPECTED_AMOUNT_TEXT,
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(ProjectionError::RelationEvidenceMismatch)
    );
    let honest = Outcome::Match {
        check: STOPPED,
        observed_days: 30,
        component: Component::Priced {
            monthly_micros: MONTHLY_MICROS,
        },
    };
    ensure_eq!(
        savings::recommendation(
            view_finding,
            honest,
            "0.320001",
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(ProjectionError::RelationEvidenceMismatch)
    );
    let valid_assessment = assessed_priced(&view, honest)?;
    let safe = safe_report(&view)?;
    ensure_eq!(
        savings::project_assessment_csv(
            &valid_assessment,
            &view,
            &safe,
            projection_context("USD", BillingPeriod::Monthly),
        )?,
        format!("{SAVINGS_CSV_HEADER}{EXPECTED_CSV_ROW}")
    );
    let zero_finding = finding_for(b"cur://webs05-misprice-zero", 0)?;
    let zero_view = view_for(
        &zero_finding,
        &key,
        b"cur://webs05-misprice-zero",
        SectionStatus::Complete,
    )?;
    let zero_view_finding = zero_view.findings().next().ok_or("no finding")?;
    ensure_eq!(
        savings::recommendation(
            zero_view_finding,
            honest,
            EXPECTED_AMOUNT_TEXT,
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(ProjectionError::RelationEvidenceMismatch)
    );
    Ok(())
}

#[test]
fn identity_not_bound_when_finding_belongs_to_sibling_rule() -> Result<(), Box<dyn Error>> {
    let key = volume_key()?;
    let finding = finding_for(b"cur://webs05-sibling", MONTHLY_MICROS_U64)?;
    let view = view_for(
        &finding,
        &key,
        b"cur://webs05-sibling",
        SectionStatus::Complete,
    )?;
    let view_finding = view.findings().next().ok_or("no finding")?;
    let sibling_outcome = classify(UNCLAIMED, valid_unclaimed_evidence(14)?)?;
    ensure_eq!(
        savings::recommendation(
            view_finding,
            sibling_outcome,
            EXPECTED_AMOUNT_TEXT,
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(ProjectionError::RelationEvidenceMismatch)
    );
    let sections = view.sections();
    ensure_eq!(
        savings::current_finding(
            sections,
            "webs05-savings",
            RULE_VERSION,
            SUBJECT_KEY,
            &key,
            PERIOD,
            UNCLAIMED,
        ),
        Err(ProjectionError::IdentityNotBound)
    );
    ensure_eq!(
        savings::current_finding(
            sections,
            "webs05-savings",
            RULE_VERSION,
            SUBJECT_KEY,
            &key,
            PERIOD + 1,
            STOPPED,
        ),
        Err(ProjectionError::IdentityNotBound)
    );
    let other_region = ResourceKey {
        account: key.account.clone(),
        region: Region::parse("us-west-2")?,
        kind: key.kind.clone(),
        id: key.id.clone(),
    };
    ensure_eq!(
        savings::current_finding(
            sections,
            "webs05-savings",
            RULE_VERSION,
            SUBJECT_KEY,
            &other_region,
            PERIOD,
            STOPPED,
        ),
        Err(ProjectionError::IdentityNotBound)
    );
    ensure!(
        savings::current_finding(
            sections,
            "webs05-savings",
            RULE_VERSION,
            SUBJECT_KEY,
            &key,
            PERIOD,
            UNCLAIMED,
        )
        .is_ok()
    );
    ensure_eq!(
        savings::current_finding(
            sections,
            "webs05-savings",
            b"2",
            SUBJECT_KEY,
            &key,
            PERIOD,
            STOPPED,
        ),
        Err(ProjectionError::IdentityNotBound)
    );
    ensure_eq!(
        savings::current_finding(
            sections,
            "webs05-savings",
            RULE_VERSION,
            b"vol-other",
            &key,
            PERIOD,
            STOPPED,
        ),
        Err(ProjectionError::IdentityNotBound)
    );
    ensure_eq!(
        savings::current_finding(
            sections,
            "webs05-absent-section",
            RULE_VERSION,
            SUBJECT_KEY,
            &key,
            PERIOD,
            STOPPED,
        ),
        Err(ProjectionError::IdentityNotBound)
    );
    Ok(())
}

#[test]
fn current_recommendation_binds_and_prices_only_the_exact_identity() -> Result<(), Box<dyn Error>> {
    let key = volume_key()?;
    let finding = finding_for(b"cur://webs05-current", MONTHLY_MICROS_U64)?;
    let view = view_for(
        &finding,
        &key,
        b"cur://webs05-current",
        SectionStatus::Complete,
    )?;
    let outcome = classify(STOPPED, valid_stopped_evidence(30)?)?;
    let assessment = assessed_priced(&view, outcome)?;
    let safe = safe_report(&view)?;
    ensure_eq!(
        savings::project_assessment_csv(
            &assessment,
            &view,
            &safe,
            projection_context("USD", BillingPeriod::Monthly),
        )?,
        format!("{SAVINGS_CSV_HEADER}{EXPECTED_CSV_ROW}")
    );
    ensure_eq!(
        savings::current_recommendation(
            view.sections(),
            Outcome::NoMatch(Exclusion::BelowThreshold),
            EXPECTED_AMOUNT_TEXT,
            finding_identity(&key, STOPPED),
            projection_context("USD", BillingPeriod::Monthly),
        ),
        Ok(None)
    );
    Ok(())
}
