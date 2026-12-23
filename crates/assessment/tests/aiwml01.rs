use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use inventory_assessment::evidence::view::{
    FindingView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput,
    SectionStatus, ViewBuilder,
};
use inventory_assessment::report::redaction::{RedactionPolicy, share_view};
use inventory_assessment::waste::wml01::consumer::{
    ProjectionError, project_savings_batch, project_savings_row,
};
use inventory_assessment::waste::wml01::{
    CheckId, Classification, ELIGIBLE_KIND, EndpointEvidence, NotAssessedReason, OBSERVATION_DAYS,
    QuoteBinding, QuoteSource, RateQuote, SignalSource, classify, required_minimum_replicas,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use std::error::Error;

fn finding(check: CheckId, reference: u8, period: u64) -> Result<Finding, Box<dyn Error>> {
    let envelope = Envelope::new(
        EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
        CoverageClass::Fresh,
        ReasonCode::None,
        1_735_689_600_000,
        1000,
        AmountBasis::Gross { usd_micros: 1 },
    )?;
    Ok(Finding::new(
        check.finding_rule_id(),
        b"1",
        b"ep-0abc1234",
        b"sagemaker://endpoint-metrics",
        EvidenceReference::from_bytes([reference; 32]),
        period,
        envelope,
    )?)
}

fn evidence(
    finding: FindingView<'_>,
    check: CheckId,
    configured: u64,
    samples: [Option<i128>; OBSERVATION_DAYS],
) -> EndpointEvidence {
    EndpointEvidence {
        deployed_digest: Some(*finding.resource().digest().as_bytes()),
        period: Some(finding.finding().period()),
        evidence_reference: Some(
            *finding
                .finding()
                .selected_provenance()
                .evidence_reference()
                .as_bytes(),
        ),
        finding_id: Some(*finding.stable_id().as_bytes()),
        kind: ELIGIBLE_KIND,
        source: Some(match check {
            CheckId::IdleEndpoint => SignalSource::CloudWatchDailyInvocations,
            CheckId::OversizedInferenceMinimum => SignalSource::CloudWatchDailyP95Concurrency,
        }),
        daily_invocations: (check == CheckId::IdleEndpoint).then_some(samples),
        daily_p95_concurrent_requests: (check == CheckId::OversizedInferenceMinimum)
            .then_some(samples),
        configured_min_replicas: Some(configured),
        instance_type_digest: Some([11; 32]),
        standby_owner: Some(false),
        excluded_capacity_floor: false,
    }
}

fn quote(
    finding: FindingView<'_>,
    baseline: u64,
    alternative: u64,
    baseline_price: i128,
    alternative_price: i128,
) -> RateQuote {
    let Some(binding) = QuoteBinding::new(
        *finding.resource().digest().as_bytes(),
        *finding.stable_id().as_bytes(),
        *finding
            .finding()
            .selected_provenance()
            .evidence_reference()
            .as_bytes(),
        finding.finding().period(),
        [11; 32],
        baseline,
        alternative,
    ) else {
        return RateQuote::unbound(Some(baseline_price), Some(alternative_price));
    };
    RateQuote::paired(
        binding,
        baseline_price,
        alternative_price,
        QuoteSource::SyntheticFixture,
    )
}

#[test]
fn contract_ids_and_required_minimum_boundaries() {
    assert_eq!(CheckId::IdleEndpoint.as_str(), "ml.idle_sagemaker_endpoint");
    assert_eq!(
        CheckId::OversizedInferenceMinimum.as_str(),
        "ml.oversized_inference_minimum"
    );
    assert_eq!(required_minimum_replicas(2), Some(3));
    assert_eq!(required_minimum_replicas(3), Some(4));
    assert_eq!(
        required_minimum_replicas(14_757_395_258_967_641_292),
        Some(u64::MAX),
    );
    assert_eq!(required_minimum_replicas(14_757_395_258_967_641_293), None);
}

#[test]
fn public_classifier_rejects_incomplete_windows_and_preserves_recovery()
-> Result<(), Box<dyn Error>> {
    let account = AccountId::parse("123456789012")?;
    let key = ResourceKey {
        account,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse(ELIGIBLE_KIND)?,
        id: ResourceId::parse("ep-0abc1234")?,
    };
    let idle = finding(CheckId::IdleEndpoint, 17, 30)?;
    let over = finding(CheckId::OversizedInferenceMinimum, 18, 30)?;
    let coverage = [ResourceCoverageEvidence::new(
        &key,
        Eligibility::Eligible,
        true,
        b"sagemaker://endpoint-metrics",
    )];
    let findings = [&idle, &over];
    let source_links = [(&key, b"sagemaker://endpoint-metrics".as_slice())];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "ml",
        status: SectionStatus::Complete,
        findings: &findings,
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
        source_links: &source_links,
        scope_explanations: &[],
        observed_at_ms: 1_735_689_600_000,
    })?;
    let view = builder.finish();
    let policy = RedactionPolicy::new(&[], &[], &[]).with_cost_consent();
    let safe = share_view(&view, &policy)?;
    let idle_view = view
        .findings()
        .find(|candidate| candidate.finding().rule_id() == CheckId::IdleEndpoint.finding_rule_id())
        .ok_or("idle finding missing")?;
    let over_view = view
        .findings()
        .find(|candidate| {
            candidate.finding().rule_id() == CheckId::OversizedInferenceMinimum.finding_rule_id()
        })
        .ok_or("oversized finding missing")?;
    let idle_ev = evidence(
        idle_view,
        CheckId::IdleEndpoint,
        4,
        [Some(0); OBSERVATION_DAYS],
    );
    let idle_quote = quote(idle_view, 4, 0, 4_000, 0);
    assert_eq!(
        classify(CheckId::IdleEndpoint, &idle_ev, idle_quote),
        Classification::Priced {
            monthly_savings_micros: 4_000
        }
    );
    let idle_csv = project_savings_row(
        CheckId::IdleEndpoint,
        &view,
        &safe,
        idle_view,
        idle_ev,
        idle_quote,
    )?;
    assert!(idle_csv.contains("123456789012,0.004000,USD,monthly,"));

    let mut one_invocation = [Some(0); OBSERVATION_DAYS];
    one_invocation[0] = Some(1);
    assert_eq!(
        classify(
            CheckId::IdleEndpoint,
            &evidence(idle_view, CheckId::IdleEndpoint, 4, one_invocation),
            idle_quote
        ),
        Classification::NotEligible
    );
    let mut incomplete = [Some(0); OBSERVATION_DAYS];
    incomplete[29] = None;
    assert_eq!(
        classify(
            CheckId::IdleEndpoint,
            &evidence(idle_view, CheckId::IdleEndpoint, 4, incomplete),
            idle_quote
        ),
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );

    let over_ev = evidence(
        over_view,
        CheckId::OversizedInferenceMinimum,
        4,
        [Some(2); OBSERVATION_DAYS],
    );
    let over_quote = quote(over_view, 4, 3, 4_000, 3_000);
    let over_csv = project_savings_row(
        CheckId::OversizedInferenceMinimum,
        &view,
        &safe,
        over_view,
        over_ev,
        over_quote,
    )?;
    assert!(over_csv.contains("123456789012,0.001000,USD,monthly,"));
    let p95_three = evidence(
        over_view,
        CheckId::OversizedInferenceMinimum,
        4,
        [Some(3); OBSERVATION_DAYS],
    );
    assert_eq!(
        classify(
            CheckId::OversizedInferenceMinimum,
            &p95_three,
            quote(over_view, 4, 4, 4_000, 4_000)
        ),
        Classification::NotEligible
    );
    let mut missing_p95 = [Some(2); OBSERVATION_DAYS];
    missing_p95[12] = None;
    assert_eq!(
        classify(
            CheckId::OversizedInferenceMinimum,
            &evidence(
                over_view,
                CheckId::OversizedInferenceMinimum,
                4,
                missing_p95
            ),
            over_quote
        ),
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );

    let rejected = project_savings_row(
        CheckId::OversizedInferenceMinimum,
        &view,
        &safe,
        idle_view,
        idle_ev,
        idle_quote,
    );
    assert_eq!(rejected, Err(ProjectionError::FindingRuleMismatch));
    let recovered = project_savings_row(
        CheckId::IdleEndpoint,
        &view,
        &safe,
        idle_view,
        idle_ev,
        idle_quote,
    )?;
    assert_eq!(recovered, idle_csv);
    let batch = project_savings_batch(
        &view,
        &safe,
        &[
            (CheckId::IdleEndpoint, idle_view, idle_ev, idle_quote),
            (
                CheckId::OversizedInferenceMinimum,
                over_view,
                over_ev,
                over_quote,
            ),
        ],
    )?;
    assert_eq!(batch.matches("\r\n").count(), 3);
    let duplicate = project_savings_batch(
        &view,
        &safe,
        &[
            (CheckId::IdleEndpoint, idle_view, idle_ev, idle_quote),
            (CheckId::IdleEndpoint, idle_view, idle_ev, idle_quote),
        ],
    );
    assert_eq!(duplicate, Err(ProjectionError::DuplicateBinding));
    Ok(())
}
