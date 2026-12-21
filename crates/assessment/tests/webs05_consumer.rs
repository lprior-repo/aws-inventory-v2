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
    AssessmentView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput,
    SectionStatus, ViewBuilder,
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
const EXPECTED_AMOUNT: &str = "0.320000";
const EXPECTED_ROW: &str = "123456789012,0.320000,USD,monthly,known\r\n";
const SOURCE: &[u8] = b"cur://webs05-consumer";

#[derive(Clone, Copy)]
struct Case {
    check: CheckId,
    subject: &'static [u8],
    threshold: i128,
    window: i128,
    valid: Evidence,
    active: Evidence,
}

fn monthly_rate(currency: Currency) -> MonthlyRateEvidence {
    rate_for_usage_type(currency, Some("EBS:VolumeUsage.gp3"))
        .expect("fixture rate has a valid EBS capacity meter")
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
        offer["products"]["WEB-S05"]["attributes"]["usagetype"] = serde_json::json!(usage_type);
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
) -> Evidence {
    Evidence {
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
        monthly_rate: Some(monthly_rate(Currency::USD)),
        price_scope_complete: true,
    }
}

fn cases() -> [Case; 2] {
    let stopped = evidence(Some(InstanceState::Stopped), None, 30, 90);
    let mut stopped_active = stopped;
    stopped_active.instance_state = Some(InstanceState::Running);
    let unclaimed = evidence(None, Some(ClaimState::Released), 14, 30);
    let mut unclaimed_active = unclaimed;
    unclaimed_active.claim_state = Some(ClaimState::Bound);
    [
        Case {
            check: STOPPED,
            subject: b"vol-0web05stopped",
            threshold: 30,
            window: 90,
            valid: stopped,
            active: stopped_active,
        },
        Case {
            check: UNCLAIMED,
            subject: b"vol-0web05unclaimed",
            threshold: 14,
            window: 30,
            valid: unclaimed,
            active: unclaimed_active,
        },
    ]
}

fn sibling(check: CheckId) -> CheckId {
    match check {
        STOPPED => UNCLAIMED,
        UNCLAIMED => STOPPED,
    }
}

fn observation(case: &Case, check: CheckId, evidence: Evidence) -> Observation<'static> {
    Observation {
        subject_key: case.subject,
        check,
        evidence,
    }
}

fn one(case: &Case, evidence: Evidence) -> Result<Assessment<'static>, AssessmentError> {
    let assessments = assess_observations(&[observation(case, case.check, evidence)])?;
    assert_eq!(assessments.len(), 1);
    Ok(assessments[0])
}

fn volume_key(subject: &[u8]) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::EC2::Volume")?,
        id: ResourceId::parse(std::str::from_utf8(subject)?)?,
    })
}

fn finding_for(assessment: &Assessment<'_>, usd_micros: u64) -> Result<Finding, Box<dyn Error>> {
    finding_with_reference(assessment, usd_micros, [5; 32])
}

fn finding_with_reference(
    assessment: &Assessment<'_>,
    usd_micros: u64,
    reference: [u8; 32],
) -> Result<Finding, Box<dyn Error>> {
    let mut scope = Vec::new();
    scope.try_reserve_exact(16)?;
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
        assessment.rule_id().as_bytes(),
        RULE_VERSION,
        assessment.subject_key,
        SOURCE,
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
    let coverage: Vec<_> = keys
        .iter()
        .map(|key| ResourceCoverageEvidence::new(key, Eligibility::Eligible, true, SOURCE))
        .collect();
    let source_links: Vec<_> = keys.iter().map(|key| (key, SOURCE)).collect();
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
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
    })?;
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
    let key = volume_key(assessment.subject_key)?;
    // The fixture's recorded price is independent of the classifier output.
    // Even adverse and unpriced cases retain it, proving the outcome gate
    // cannot republish a stale successful amount.
    let finding = finding_for(assessment, EXPECTED_MICROS as u64)?;
    let view = view_for(assessment, &finding, &key)?;
    let safe = safe_report(&view)?;
    let observation = Observation {
        subject_key: assessment.subject_key,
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
    assert_eq!(
        assessment.outcome,
        Outcome::Match {
            check: assessment.check,
            observed_days: assessment.evidence.observed_days.unwrap(),
            component: Component::Priced {
                monthly_micros: EXPECTED_MICROS,
            },
        }
    );
    assert!(assessment.remediation().is_some());
}

fn assert_header_only(csv: &str) {
    assert_eq!(csv, SAVINGS_CSV_HEADER);
    assert!(!csv.contains(EXPECTED_AMOUNT));
    assert!(!csv.contains(",0,"));
}

#[test]
fn capacity_meter_rejection_is_publicly_unpriced() -> Result<(), Box<dyn Error>> {
    assert!(rate_for_usage_type(Currency::USD, None).is_none());
    assert!(rate_for_usage_type(Currency::USD, Some("EBS:VolumeUsage.gp2")).is_none());
    assert!(rate_for_usage_type(Currency::USD, Some("EBS:VolumeUsage.gp3-extra")).is_none());

    let case = cases()[0];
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
    let shared_evidence = evidence(
        Some(InstanceState::Stopped),
        Some(ClaimState::Released),
        30,
        90,
    );
    let observations = [
        Observation {
            subject_key: subject,
            check: STOPPED,
            evidence: shared_evidence,
        },
        Observation {
            subject_key: subject,
            check: UNCLAIMED,
            evidence: shared_evidence,
        },
    ];
    for ordered in [observations, [observations[1], observations[0]]] {
        let assessments = assess_observations(&ordered)?;
        assert_eq!(assessments.len(), 2);
        for assessment in &assessments {
            assert_priced(assessment);
        }

        let findings = [
            finding_for(&assessments[0], EXPECTED_MICROS as u64)?,
            finding_for(&assessments[1], EXPECTED_MICROS as u64)?,
        ];
        let references = [&findings[0], &findings[1]];
        let key = volume_key(subject)?;
        let keys = [key];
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
fn same_capacity_on_distinct_volumes_is_credited_for_each() -> Result<(), Box<dyn Error>> {
    let first_subject = b"vol-0web05first";
    let second_subject = b"vol-0web05second";
    let first_evidence = evidence(
        Some(InstanceState::Stopped),
        Some(ClaimState::Released),
        30,
        90,
    );
    let second_evidence = evidence(Some(InstanceState::Stopped), None, 30, 90);
    let observations = [
        Observation {
            subject_key: first_subject,
            check: STOPPED,
            evidence: first_evidence,
        },
        Observation {
            subject_key: first_subject,
            check: UNCLAIMED,
            evidence: first_evidence,
        },
        Observation {
            subject_key: second_subject,
            check: STOPPED,
            evidence: second_evidence,
        },
    ];
    let assessments = assess_observations(&observations)?;
    assert_eq!(assessments.len(), 3);
    for assessment in &assessments {
        assert_priced(assessment);
    }
    let findings = [
        finding_for(&assessments[0], EXPECTED_MICROS as u64)?,
        finding_for(&assessments[1], EXPECTED_MICROS as u64)?,
        finding_for(&assessments[2], EXPECTED_MICROS as u64)?,
    ];
    let finding_refs = [&findings[0], &findings[1], &findings[2]];
    let keys = [volume_key(first_subject)?, volume_key(second_subject)?];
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
fn stopped_capacity_is_canonical_when_same_subject_observations_disagree()
-> Result<(), Box<dyn Error>> {
    let subject = b"vol-0web05mismatch";
    let mut stopped_evidence = evidence(
        Some(InstanceState::Stopped),
        Some(ClaimState::Released),
        40,
        90,
    );
    stopped_evidence.provisioned_gib = Some(40);
    stopped_evidence.priced_gib = Some(40);
    let mut unclaimed_evidence = stopped_evidence;
    unclaimed_evidence.provisioned_gib = Some(80);
    unclaimed_evidence.priced_gib = Some(80);
    let observations = [
        Observation {
            subject_key: subject,
            check: STOPPED,
            evidence: stopped_evidence,
        },
        Observation {
            subject_key: subject,
            check: UNCLAIMED,
            evidence: unclaimed_evidence,
        },
    ];
    let expected_row = "123456789012,0.320000,USD,monthly,known\r\n";

    for ordered in [observations, [observations[1], observations[0]]] {
        let assessments = assess_observations(&ordered)?;
        assert_eq!(assessments.len(), 2);
        let findings = [
            finding_for(
                &assessments[0],
                if assessments[0].check == STOPPED {
                    320_000
                } else {
                    640_000
                },
            )?,
            finding_for(
                &assessments[1],
                if assessments[1].check == STOPPED {
                    320_000
                } else {
                    640_000
                },
            )?,
        ];
        let finding_refs = [&findings[0], &findings[1]];
        let key = volume_key(subject)?;
        let keys = [key];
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
                assert_eq!(csv, SAVINGS_CSV_HEADER);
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
    fn same_subject_monthly_capacity_is_credited_once_for_bounded_valid_evidence(
        observed_days in 0_i128..=90,
        provisioned_gib in 1_i128..=128,
        reverse_order in any::<bool>(),
    ) {
        let subject = b"vol-0web05property";
        let mut shared_evidence = evidence(
            Some(InstanceState::Stopped),
            Some(ClaimState::Released),
            observed_days,
            90,
        );
        shared_evidence.provisioned_gib = Some(provisioned_gib);
        shared_evidence.priced_gib = Some(provisioned_gib);
        let stopped = Observation {
            subject_key: subject,
            check: STOPPED,
            evidence: shared_evidence,
        };
        let unclaimed = Observation {
            subject_key: subject,
            check: UNCLAIMED,
            evidence: shared_evidence,
        };
        let observations = if reverse_order {
            [unclaimed, stopped]
        } else {
            [stopped, unclaimed]
        };
        let assessments = assess_observations(&observations).unwrap();
        prop_assert_eq!(assessments.len(), 2);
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
        prop_assert_eq!(
            assessments.iter().find(|item| item.check == STOPPED).unwrap().outcome,
            stopped_expected,
        );
        prop_assert_eq!(
            assessments.iter().find(|item| item.check == UNCLAIMED).unwrap().outcome,
            unclaimed_expected,
        );

        let findings = [
            finding_for(&assessments[0], expected_micros as u64).unwrap(),
            finding_for(&assessments[1], expected_micros as u64).unwrap(),
        ];
        let finding_refs = [&findings[0], &findings[1]];
        let key = volume_key(subject).unwrap();
        let keys = [key];
        let view = view_for_batch(&finding_refs, &keys).unwrap();
        let safe = safe_report(&view).unwrap();
        let csv = savings::project_observations_csv(
            &observations,
            &view,
            &safe,
            "webs05-consumer",
            RULE_VERSION,
            PERIOD,
            "USD",
            BillingPeriod::Monthly,
        ).unwrap();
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

        // Project both IDs separately against one joint view; exactly one
        // standalone output may credit the same proven monthly capacity.
        let mut standalone_outputs = Vec::new();
        for assessment in &assessments {
            standalone_outputs.push(savings::project_assessment_csv(
                assessment,
                &view,
                &safe,
                "webs05-consumer",
                RULE_VERSION,
                PERIOD,
                "USD",
                BillingPeriod::Monthly,
            ).unwrap());
        }
        let standalone_rows = standalone_outputs.iter()
            .map(|output| output.matches("123456789012,").count())
            .sum::<usize>();
        prop_assert_eq!(standalone_rows, expected_row_count);
        if expected_row_count == 1 {
            prop_assert_eq!(
                standalone_outputs.iter().find(|output| output.contains("123456789012,")),
                Some(&expected_csv),
            );
        } else {
            prop_assert!(standalone_outputs.iter().all(|output| output == SAVINGS_CSV_HEADER));
        }
        if observed_days >= 14 {
            let unclaimed = assessments
                .iter()
                .find(|assessment| assessment.check == UNCLAIMED)
                .unwrap();
            let unclaimed_finding = finding_for(unclaimed, expected_micros as u64).unwrap();
            let unclaimed_key = volume_key(subject).unwrap();
            let unclaimed_view = view_for(unclaimed, &unclaimed_finding, &unclaimed_key).unwrap();
            let unclaimed_safe = safe_report(&unclaimed_view).unwrap();
            let independent_csv = savings::project_assessment_csv(
                unclaimed,
                &unclaimed_view,
                &unclaimed_safe,
                "webs05-consumer",
                RULE_VERSION,
                PERIOD,
                "USD",
                BillingPeriod::Monthly,
            ).unwrap();
            prop_assert_eq!(
                independent_csv,
                format!("{SAVINGS_CSV_HEADER}123456789012,{expected_amount},USD,monthly,known\r\n"),
            );
        }
    }
}

fn valid_examples_are_isolated_and_duplicate_evidence_is_idempotent() -> Result<(), Box<dyn Error>>
{
    for case in cases() {
        let other = sibling(case.check);
        let assessments = assess_observations(&[
            observation(&case, case.check, case.valid),
            observation(&case, case.check, case.valid),
            observation(&case, other, case.valid),
        ])?;
        assert_eq!(assessments.len(), 2, "one item per subject and ID");
        let own = &assessments[0];
        let other = &assessments[1];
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
    for case in cases() {
        for (days, matches) in [
            (case.threshold - 1, false),
            (case.threshold, true),
            (case.threshold + 1, true),
        ] {
            let mut evidence = case.valid;
            evidence.observed_days = Some(days);
            let assessments = assess_observations(&[
                observation(&case, case.check, evidence),
                observation(&case, case.check, evidence),
            ])?;
            assert_eq!(assessments.len(), 1);
            let assessment = &assessments[0];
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
    for case in cases() {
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
        let eur_rate = monthly_rate(Currency::parse("EUR").expect("fixture currency is valid"));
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
    for case in cases() {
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
    for case in cases() {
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
    for case in cases() {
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
    for case in cases() {
        let assessment = one(&case, case.valid)?;
        let key = volume_key(assessment.subject_key)?;
        let first = finding_with_reference(&assessment, EXPECTED_MICROS as u64, [5; 32])?;
        let second = finding_with_reference(&assessment, EXPECTED_MICROS as u64, [6; 32])?;
        for findings in [[&first, &second], [&second, &first]] {
            let view = view_for_findings(&assessment, &findings, &key)?;
            assert_eq!(
                savings::current_finding(
                    view.sections(),
                    "webs05-consumer",
                    RULE_VERSION,
                    assessment.subject_key,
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
    for case in cases() {
        let mut conflicting = case.valid;
        conflicting.provisioned_gib = Some(PROVISIONED_GIB + 1);
        assert_eq!(
            assess_observations(&[
                observation(&case, case.check, case.valid),
                observation(&case, case.check, conflicting),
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
    let [stopped, unclaimed] = cases();
    let observations = [
        observation(&stopped, stopped.check, stopped.valid),
        observation(&stopped, stopped.check, stopped.valid),
        observation(&unclaimed, unclaimed.check, unclaimed.valid),
    ];
    let assessments = assess_observations(&observations)?;
    let first_finding = finding_for(&assessments[0], EXPECTED_MICROS as u64)?;
    let second_finding = finding_for(&assessments[1], EXPECTED_MICROS as u64)?;
    let keys = [
        volume_key(assessments[0].subject_key)?,
        volume_key(assessments[1].subject_key)?,
    ];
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
    let case = cases()[0];
    let assessment = one(&case, case.valid)?;
    let key = volume_key(assessment.subject_key)?;
    let finding = finding_for(&assessment, EXPECTED_MICROS as u64)?;
    let view = view_for(&assessment, &finding, &key)?;
    let safe = safe_report(&view)?;
    let observations = [observation(&case, case.check, case.valid)];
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
    let case = cases()[0];
    let key = volume_key(case.subject)?;
    let assessment = one(&case, case.valid)?;
    let finding = finding_for(&assessment, EXPECTED_MICROS as u64)?;
    let view = view_for(&assessment, &finding, &key)?;
    let safe = safe_report(&view)?;
    let valid = [observation(&case, case.check, case.valid)];
    let mut adverse_evidence = case.valid;
    adverse_evidence.observation_window_days = None;
    let adverse = [observation(&case, case.check, adverse_evidence)];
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
    for case in cases() {
        let assessment = one(&case, case.valid)?;
        let key = volume_key(assessment.subject_key)?;
        let finding = finding_for(&assessment, EXPECTED_MICROS as u64)?;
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
