//! End-to-end projection of the webs05 EBS retention checks through the
//! production `waste::webs05::savings` module and the existing public
//! savings boundary (`report::csv::savings`).
//!
//! The pure classifier in `waste::webs05` decides valid, rejected and
//! recovered states; the production `recommendation` fn fails closed on
//! unpriced/excluded/unknown outcomes, rejects an outcome whose micros
//! differ from the finding's recorded `AmountBasis` (overt mispricing), and
//! binds the exact identity (registered rule ID + version + subject +
//! period) in the current sections only; `encode_savings_csv` performs all
//! CSV projection. The priced micros are USD micros (six fractional digits),
//! so 40 GiB at 8,000 USD-micros per GiB-month is 320,000 micros = exactly
//! `0.320000` USD — asserted to that precision, never rounded. No second
//! engine and no CSV is written here.
use std::error::Error;

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use inventory_assessment::evidence::view::{
    AssessmentView, FindingView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator,
    SectionInput, SectionStatus, ViewBuilder,
};
use inventory_assessment::prices::p01::Currency;
use inventory_assessment::prices::p02::{PriceInstant, ingest_offer_file};
use inventory_assessment::prices::rate::{RateQuery, resolve_rate};
use inventory_assessment::report::csv::savings::{
    BillingPeriod, SAVINGS_CSV_HEADER, SavingsRecommendationInput, UNKNOWN_SAVINGS_COVERAGE,
    encode_savings_csv,
};
use inventory_assessment::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
use inventory_assessment::waste::webs05::MonthlyRateEvidence;
use inventory_assessment::waste::webs05::savings;
use inventory_assessment::waste::webs05::savings::{
    ProjectionError, priced_monthly_micros, recommendation, savings_amount_text,
};
use inventory_assessment::waste::webs05::{
    CheckId, ClaimState, Component, Evidence, Exclusion, InstanceState, Outcome, ResourceKind,
    Unknown, Unpriced, VolumeApiName, classify as classify_with_region,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_fleet_core::Partition;

const STOPPED: CheckId = CheckId::StoppedInstanceRetention;
const UNCLAIMED: CheckId = CheckId::UnclaimedKubernetesDisk;
const RULE_VERSION: &[u8] = b"1";
/// 8,000 USD-micros per GiB-month (0.008 USD/GiB-month), the resolved rate
/// the fixtures price from.
const USD_MICROS_PER_GIB_MONTH: i128 = 8_000;
const PROVISIONED_GIB: i128 = 40;
/// 320,000 USD-micros: 40 GiB x 8,000 micros — exactly `0.320000` USD.
const MONTHLY_MICROS: i128 = PROVISIONED_GIB * USD_MICROS_PER_GIB_MONTH;
const MONTHLY_MICROS_U64: u64 = 320_000;
const EXPECTED_AMOUNT_TEXT: &str = "0.320000";
const EXPECTED_CSV_ROW: &str = "123456789012,0.320000,USD,monthly,known\r\n";
const SUBJECT_KEY: &[u8] = b"vol-0web05e2e";
const OBSERVED_AT_MS: u64 = 1_735_689_600_000;
const PERIOD: u64 = 90;

fn classify(check: CheckId, evidence: Evidence) -> Outcome {
    let region = Region::parse("us-east-1").expect("valid fixture region");
    classify_with_region(check, evidence, &region)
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
            dimensions: &[("regionCode", "us-east-1")],
            term_type: "OnDemand",
            dimension_code: "WEB-S05.TERM.RATE",
            currency,
            at,
            tier: 0,
        },
    )?;
    Ok(MonthlyRateEvidence::from_resolved(
        resolved,
        &region,
        at,
        "WEB-S05",
        VolumeApiName::Gp3,
    )?)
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

fn safe_report<'view, 'data>(
    view: &'view AssessmentView<'data>,
) -> Result<ShareSafeReport<'data>, Box<dyn Error>> {
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
    share_view(view, &policy)
}

fn volume_key() -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::EC2::Volume")?,
        id: ResourceId::parse(std::str::from_utf8(SUBJECT_KEY)?)?,
    })
}

/// Projects one classifier match through the production `recommendation` fn
/// and the public CSV encoder. The recommendation binds the real
/// `FindingView`; the amount is the exact rendering of the classifier's own
/// micros; the currency and monthly period are the terms the resolved
/// GiB-month rate was proven in.
fn project_priced(view: &AssessmentView<'_>, outcome: Outcome) -> Result<String, Box<dyn Error>> {
    let finding = view.findings().next().ok_or("view has no finding")?;
    let amount = priced_amount(outcome)?;
    let Some(recommendation) =
        recommendation(finding, outcome, &amount, "USD", BillingPeriod::Monthly)?
    else {
        return Err("priced outcome produced no recommendation".into());
    };
    let safe = safe_report(view)?;
    encode_savings_csv(view, &safe, &[recommendation]).map_err(Into::into)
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
fn micros_render_as_exact_usd_decimals() {
    // 320,000 micros is exactly 0.320000 USD — six fractional digits, no
    // rounding, no unit conversion drift.
    assert_eq!(
        savings_amount_text(MONTHLY_MICROS).as_deref(),
        Some("0.320000")
    );
    assert_eq!(savings_amount_text(1_000_000).as_deref(), Some("1.000000"));
    assert_eq!(savings_amount_text(1).as_deref(), Some("0.000001"));
    assert_eq!(savings_amount_text(1_500_000).as_deref(), Some("1.500000"));
    // Zero and negative amounts are never silently rendered; fractional
    // micros are rendered exactly by padding the remainder (1_500_001 micros
    // is exactly 1.500001, never rounded away).
    assert_eq!(savings_amount_text(0), None);
    assert_eq!(savings_amount_text(-1), None);
    assert_eq!(savings_amount_text(1_500_001).as_deref(), Some("1.500001"));
    assert_eq!(savings_amount_text(320_001).as_deref(), Some("0.320001"));
    // A priced classifier outcome never carries zero; the projection reports
    // no priced micros rather than a fabricated claim.
    assert_eq!(
        priced_monthly_micros(Outcome::Match {
            check: STOPPED,
            observed_days: 30,
            component: Component::Priced { monthly_micros: 0 },
        }),
        None
    );
}

#[test]
fn valid_match_projects_exact_proven_savings() -> Result<(), Box<dyn Error>> {
    let outcome = classify(STOPPED, valid_stopped_evidence(30)?);
    assert_eq!(
        outcome,
        Outcome::Match {
            check: STOPPED,
            observed_days: 30,
            component: Component::Priced {
                monthly_micros: MONTHLY_MICROS
            },
        }
    );
    assert_eq!(priced_amount(outcome)?, EXPECTED_AMOUNT_TEXT);
    let key = volume_key()?;
    let finding = finding_for(b"cur://webs05-success", test_micros!())?;
    let view = view_for(
        &finding,
        &key,
        b"cur://webs05-success",
        SectionStatus::Complete,
    )?;
    let csv = project_priced(&view, outcome)?;
    assert_eq!(csv, format!("{SAVINGS_CSV_HEADER}{EXPECTED_CSV_ROW}"));
    let view_finding = view.findings().next().ok_or("view has no finding")?;
    assert_eq!(view_finding.finding().period(), PERIOD);
    Ok(())
}

#[test]
fn released_claim_prices_only_the_unclaimed_id() -> Result<(), Box<dyn Error>> {
    let outcome = classify(UNCLAIMED, valid_unclaimed_evidence(14)?);
    assert!(matches!(
        outcome,
        Outcome::Match {
            check: CheckId::UnclaimedKubernetesDisk,
            component: Component::Priced { .. },
            ..
        }
    ));
    let key = volume_key()?;
    let finding = finding_for_check(UNCLAIMED, b"cur://webs05-unclaimed", test_micros!())?;
    let view = view_for(
        &finding,
        &key,
        b"cur://webs05-unclaimed",
        SectionStatus::Complete,
    )?;
    let csv = project_priced(&view, outcome)?;
    assert_eq!(csv, format!("{SAVINGS_CSV_HEADER}{EXPECTED_CSV_ROW}"));
    Ok(())
}

#[test]
fn adverse_unknown_projects_no_amount() -> Result<(), Box<dyn Error>> {
    let mut adverse = valid_stopped_evidence(30)?;
    adverse.dependency_scope_complete = None;
    let outcome = classify(STOPPED, adverse);
    assert_eq!(
        outcome,
        Outcome::NotAssessed(Unknown::MissingDependencyScope)
    );
    // The production recommendation fn yields no recommendation for an
    // unknown outcome — it cannot be talked into fabricating one.
    let key = volume_key()?;
    let finding = finding_for(b"cur://webs05-adverse", 0)?;
    let view = view_for(
        &finding,
        &key,
        b"cur://webs05-adverse",
        SectionStatus::Partial,
    )?;
    let view_finding = view.findings().next().ok_or("view has no finding")?;
    assert_eq!(
        recommendation(
            view_finding,
            outcome,
            EXPECTED_AMOUNT_TEXT,
            "USD",
            BillingPeriod::Monthly,
        ),
        Ok(None)
    );
    // Even a wrongly-prepared amount text is rejected: the outcome has no
    // priced component, so no recommendation is ever formed.
    let safe = safe_report(&view)?;
    let csv = encode_savings_csv(&view, &safe, &[])?;
    assert_eq!(csv, SAVINGS_CSV_HEADER);
    assert!(!csv.contains(EXPECTED_AMOUNT_TEXT));
    assert!(!csv.contains(",0,"));
    Ok(())
}

#[test]
fn unpriced_match_yields_no_recommendation_even_with_amount_text() -> Result<(), Box<dyn Error>> {
    let mut unpriced = valid_stopped_evidence(40)?;
    unpriced.monthly_rate = None;
    let outcome = classify(STOPPED, unpriced);
    assert_eq!(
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
    assert_eq!(
        recommendation(
            view_finding,
            outcome,
            EXPECTED_AMOUNT_TEXT,
            "USD",
            BillingPeriod::Monthly,
        ),
        Ok(None)
    );
    // An explicit unknown-coverage recommendation (amount None) still
    // projects the coverage text, never a zero amount.
    let unknown_recommendation =
        SavingsRecommendationInput::new(view_finding, None, "USD", BillingPeriod::Monthly)?;
    let safe = safe_report(&view)?;
    let csv = encode_savings_csv(&view, &safe, &[unknown_recommendation])?;
    assert_eq!(
        csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );
    assert!(!csv.contains(",0,"));
    Ok(())
}

#[test]
fn near_miss_is_rejected_never_projected() -> Result<(), Box<dyn Error>> {
    assert_eq!(
        classify(STOPPED, valid_stopped_evidence(30)?),
        Outcome::NoMatch(Exclusion::BelowThreshold)
    );
    assert_eq!(
        classify(UNCLAIMED, valid_unclaimed_evidence(13)?),
        Outcome::NoMatch(Exclusion::BelowThreshold)
    );
    Ok(())
}

#[test]
fn valid_adverse_recovery_never_republishes_a_stale_amount() -> Result<(), Box<dyn Error>> {
    let key = volume_key()?;
    let valid = valid_stopped_evidence(30)?;
    let first = classify(STOPPED, valid);
    let finding = finding_for(b"cur://webs05-recovery", test_micros!())?;
    let view = view_for(
        &finding,
        &key,
        b"cur://webs05-recovery",
        SectionStatus::Complete,
    )?;
    let valid_csv = project_priced(&view, first)?;
    assert_eq!(valid_csv, format!("{SAVINGS_CSV_HEADER}{EXPECTED_CSV_ROW}"));

    // Adverse: dependency-scope proof withdrawn; the production fn yields no
    // recommendation, so nothing stale is published.
    let mut adverse = valid;
    adverse.dependency_scope_complete = None;
    let adverse_outcome = classify(STOPPED, adverse);
    assert_eq!(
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
    assert_eq!(
        recommendation(
            adverse_view_finding,
            adverse_outcome,
            EXPECTED_AMOUNT_TEXT,
            "USD",
            BillingPeriod::Monthly,
        ),
        Ok(None)
    );
    let adverse_csv = encode_savings_csv(&adverse_view, &safe_report(&adverse_view)?, &[])?;
    assert_eq!(adverse_csv, SAVINGS_CSV_HEADER);
    assert!(!adverse_csv.contains(EXPECTED_AMOUNT_TEXT));

    // Recovery: fresh proven evidence at a later observation day prices a new
    // exact match; the projection binds the new finding's provenance.
    let recovered = valid_stopped_evidence(30)?;
    let recovery_outcome = classify(STOPPED, recovered);
    let recovery_finding = finding_for(b"cur://webs05-recovery-restored", test_micros!())?;
    let recovery_view = view_for(
        &recovery_finding,
        &key,
        b"cur://webs05-recovery-restored",
        SectionStatus::Complete,
    )?;
    let recovery_csv = project_priced(&recovery_view, recovery_outcome)?;
    assert_eq!(
        recovery_csv,
        format!("{SAVINGS_CSV_HEADER}{EXPECTED_CSV_ROW}")
    );
    Ok(())
}

#[test]
fn active_counterexample_is_rejected_never_projected() -> Result<(), Box<dyn Error>> {
    let mut running = valid_stopped_evidence(30)?;
    running.instance_state = Some(InstanceState::Running);
    let running_outcome = classify(STOPPED, running);
    assert_eq!(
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
    assert_eq!(
        recommendation(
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
    assert_eq!(
        classify(UNCLAIMED, bound),
        Outcome::NoMatch(Exclusion::ActiveCounterexample)
    );
    Ok(())
}

#[test]
fn protected_and_retained_states_are_excluded_from_projection() -> Result<(), Box<dyn Error>> {
    let mut protected = valid_stopped_evidence(30)?;
    protected.protected = true;
    assert_eq!(
        classify(STOPPED, protected),
        Outcome::NoMatch(Exclusion::Protected)
    );
    let mut retained = valid_unclaimed_evidence(20)?;
    retained.retained = true;
    assert_eq!(
        classify(UNCLAIMED, retained),
        Outcome::NoMatch(Exclusion::Retained)
    );
    Ok(())
}

#[test]
fn missing_priced_quantity_is_explicitly_unpriced() -> Result<(), Box<dyn Error>> {
    let mut unpriced = valid_stopped_evidence(40)?;
    unpriced.priced_gib = None;
    assert!(matches!(
        classify(STOPPED, unpriced),
        Outcome::Match {
            component: Component::Unpriced(Unpriced::MissingQuantity),
            ..
        }
    ));
    let mut mismatch = valid_stopped_evidence(30)?;
    mismatch.priced_gib = Some(PROVISIONED_GIB - 1);
    assert!(matches!(
        classify(STOPPED, mismatch),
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
    assert_eq!(
        classify(STOPPED, overflowing),
        Outcome::NotAssessed(Unknown::ArithmeticOverflow)
    );
    Ok(())
}

#[test]
fn projection_binds_the_real_view_finding_provenance() -> Result<(), Box<dyn Error>> {
    let key = volume_key()?;
    let outcome = classify(STOPPED, valid_stopped_evidence(30)?);
    let finding = finding_for(b"cur://webs05-binding", test_micros!())?;
    let view = view_for(
        &finding,
        &key,
        b"cur://webs05-binding",
        SectionStatus::Complete,
    )?;
    let view_finding = view.findings().next().ok_or("no finding")?;
    let bound = recommendation(
        view_finding,
        outcome,
        EXPECTED_AMOUNT_TEXT,
        "USD",
        BillingPeriod::Monthly,
    )?
    .ok_or("priced outcome produced no recommendation")?;
    // The recommendation binds to the finding actually in the view: stable
    // subject, evidence reference and period all come from that finding.
    assert_eq!(bound.evidence_period(), view_finding.finding().period());
    assert_eq!(
        bound.evidence_reference(),
        view_finding
            .finding()
            .selected_provenance()
            .evidence_reference()
    );
    let safe = safe_report(&view)?;
    let csv = encode_savings_csv(&view, &safe, &[bound])?;
    assert_eq!(csv, format!("{SAVINGS_CSV_HEADER}{EXPECTED_CSV_ROW}"));
    Ok(())
}

#[test]
fn invalid_currency_fails_closed() -> Result<(), Box<dyn Error>> {
    let key = volume_key()?;
    let finding = finding_for(b"cur://webs05-invalid", test_micros!())?;
    let view = view_for(
        &finding,
        &key,
        b"cur://webs05-invalid",
        SectionStatus::Complete,
    )?;
    let view_finding = view.findings().next().ok_or("no finding")?;
    // An unpriced outcome yields Ok(None), even if amount text was prepared.
    assert_eq!(
        recommendation(
            view_finding,
            Outcome::NoMatch(Exclusion::BelowThreshold),
            EXPECTED_AMOUNT_TEXT,
            "USD",
            BillingPeriod::Monthly,
        ),
        Ok(None)
    );
    assert_eq!(
        recommendation(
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
        Err(ProjectionError::InvalidCurrency)
    );
    Ok(())
}

/// Overt mispricing through the identity-bound entry point: the same gate
/// applies after an exact identity bind, so a sibling-rule price or an
/// inflated outcome can never reach the CSV through `current_recommendation`.
#[test]
fn current_recommendation_rejects_mispricing() -> Result<(), Box<dyn Error>> {
    let key = volume_key()?;
    let finding = finding_for(b"cur://webs05-misprice-current", test_micros!())?;
    let view = view_for(
        &finding,
        &key,
        b"cur://webs05-misprice-current",
        SectionStatus::Complete,
    )?;
    let outcome = classify(STOPPED, valid_stopped_evidence(30)?);
    assert!(matches!(
        outcome,
        Outcome::Match {
            component: Component::Priced { .. },
            ..
        }
    ));
    let inflated = Outcome::Match {
        check: STOPPED,
        observed_days: 30,
        component: Component::Priced {
            monthly_micros: MONTHLY_MICROS * 10,
        },
    };
    assert_eq!(
        savings::current_recommendation(
            view.sections(),
            "webs05-savings",
            inflated,
            EXPECTED_AMOUNT_TEXT,
            RULE_VERSION,
            SUBJECT_KEY,
            &key,
            PERIOD,
            STOPPED,
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(ProjectionError::AmountMismatch)
    );
    // The exact recorded micros price through the same bound entry point.
    let bound = savings::current_recommendation(
        view.sections(),
        "webs05-savings",
        outcome,
        EXPECTED_AMOUNT_TEXT,
        RULE_VERSION,
        SUBJECT_KEY,
        &key,
        PERIOD,
        STOPPED,
        "USD",
        BillingPeriod::Monthly,
    )?
    .ok_or("priced outcome produced no recommendation")?;
    let safe = safe_report(&view)?;
    let csv = encode_savings_csv(&view, &safe, &[bound])?;
    assert_eq!(csv, format!("{SAVINGS_CSV_HEADER}{EXPECTED_CSV_ROW}"));
    Ok(())
}

/// Overt mispricing: the finding's own recorded `AmountBasis` micros are the
/// authoritative price. A priced classifier outcome whose monthly micros do
/// not match that recorded basis is rejected — the projection never publishes
/// a price detached from the finding's provenance.
#[test]
fn overt_mispricing_is_rejected() -> Result<(), Box<dyn Error>> {
    let key = volume_key()?;
    let finding = finding_for(b"cur://webs05-misprice", test_micros!())?;
    let view = view_for(
        &finding,
        &key,
        b"cur://webs05-misprice",
        SectionStatus::Complete,
    )?;
    let view_finding = view.findings().next().ok_or("no finding")?;
    // The finding records 320,000 micros; the classifier outcome claims a
    // different (inflated) amount for the same scoped resource and period.
    let inflated = Outcome::Match {
        check: STOPPED,
        observed_days: 30,
        component: Component::Priced {
            monthly_micros: MONTHLY_MICROS * 10,
        },
    };
    assert_eq!(
        recommendation(
            view_finding,
            inflated,
            EXPECTED_AMOUNT_TEXT,
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(ProjectionError::AmountMismatch)
    );
    // The finding's own recorded micros price exactly as recorded.
    let honest = Outcome::Match {
        check: STOPPED,
        observed_days: 30,
        component: Component::Priced {
            monthly_micros: MONTHLY_MICROS,
        },
    };
    assert_eq!(
        recommendation(
            view_finding,
            honest,
            "0.320001",
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(ProjectionError::AmountMismatch)
    );
    let bound = recommendation(
        view_finding,
        honest,
        EXPECTED_AMOUNT_TEXT,
        "USD",
        BillingPeriod::Monthly,
    )?
    .ok_or("priced outcome produced no recommendation")?;
    let safe = safe_report(&view)?;
    let csv = encode_savings_csv(&view, &safe, &[bound])?;
    assert_eq!(csv, format!("{SAVINGS_CSV_HEADER}{EXPECTED_CSV_ROW}"));
    // A finding recorded at zero (unpriced basis) never prices: a zero
    // recorded basis cannot back a positive recommendation.
    let zero_finding = finding_for(b"cur://webs05-misprice-zero", 0)?;
    let zero_view = view_for(
        &zero_finding,
        &key,
        b"cur://webs05-misprice-zero",
        SectionStatus::Complete,
    )?;
    let zero_view_finding = zero_view.findings().next().ok_or("no finding")?;
    assert_eq!(
        recommendation(
            zero_view_finding,
            honest,
            EXPECTED_AMOUNT_TEXT,
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(ProjectionError::AmountMismatch)
    );
    Ok(())
}

#[test]
fn identity_not_bound_when_finding_belongs_to_sibling_rule() -> Result<(), Box<dyn Error>> {
    let key = volume_key()?;
    let finding = finding_for(b"cur://webs05-sibling", test_micros!())?;
    let view = view_for(
        &finding,
        &key,
        b"cur://webs05-sibling",
        SectionStatus::Complete,
    )?;
    let view_finding = view.findings().next().ok_or("no finding")?;
    let sibling_outcome = classify(UNCLAIMED, valid_unclaimed_evidence(14)?);
    assert_eq!(
        recommendation(
            view_finding,
            sibling_outcome,
            EXPECTED_AMOUNT_TEXT,
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(ProjectionError::IdentityNotBound)
    );
    // The view's finding is stamped with the stopped-retention rule id, but
    // the projection is asked to price the unclaimed-disk check: the
    // registered rule ids differ, so the identity must not bind.
    let sections = view.sections();
    assert_eq!(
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
    // A wrong period, subject, or rule version equally fails to bind; the
    // generic matcher's history search is never consulted here.
    assert_eq!(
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
        kind: key.kind,
        id: key.id.clone(),
    };
    assert_eq!(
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
    assert_eq!(
        savings::current_finding(
            sections,
            "webs05-savings",
            RULE_VERSION,
            SUBJECT_KEY,
            &key,
            PERIOD,
            STOPPED,
        ),
        Err(ProjectionError::IdentityNotBound)
    );
    assert_eq!(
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
    assert_eq!(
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
    assert_eq!(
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
    let finding = finding_for(b"cur://webs05-current", test_micros!())?;
    let view = view_for(
        &finding,
        &key,
        b"cur://webs05-current",
        SectionStatus::Complete,
    )?;
    let outcome = classify(STOPPED, valid_stopped_evidence(30)?);
    let bound = savings::current_recommendation(
        view.sections(),
        "webs05-savings",
        outcome,
        EXPECTED_AMOUNT_TEXT,
        RULE_VERSION,
        SUBJECT_KEY,
        &key,
        PERIOD,
        STOPPED,
        "USD",
        BillingPeriod::Monthly,
    )?
    .ok_or("priced outcome produced no recommendation")?;
    let safe = safe_report(&view)?;
    let csv = encode_savings_csv(&view, &safe, &[bound])?;
    assert_eq!(csv, format!("{SAVINGS_CSV_HEADER}{EXPECTED_CSV_ROW}"));
    // An unpriced outcome bound to the same exact identity yields no
    // recommendation, never a fabricated one from another rule's price.
    assert_eq!(
        savings::current_recommendation(
            view.sections(),
            "webs05-savings",
            Outcome::NoMatch(Exclusion::BelowThreshold),
            EXPECTED_AMOUNT_TEXT,
            RULE_VERSION,
            SUBJECT_KEY,
            &key,
            PERIOD,
            STOPPED,
            "USD",
            BillingPeriod::Monthly,
        ),
        Ok(None)
    );
    Ok(())
}
