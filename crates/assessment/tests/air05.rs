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

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    NextAction, ReasonCode,
};
use inventory_assessment::evidence::view::{
    FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator,
    SectionInput, SectionStatus, ViewBuilder,
};
use inventory_assessment::report::action_plan::{
    ActionPlan, ActionPlanError, ActionPlanReport, ActionScheduleInput, ActionUrgency,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

#[path = "../test_support/tests_mqr_support.rs"]
mod tests_mqr_support;
use proptest::prelude::*;
use proptest::test_runner::RngSeed;
use std::error::Error;
use tests_mqr_support::default_ec2_resource as resource;

const SOURCE: &[u8] = b"cur://aws/action-plan";

fn resource_for(index: u8) -> Result<ResourceKey, Box<dyn Error>> {
    let id = format!("i-0abc{index:04x}");
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::EC2::Instance")?,
        id: ResourceId::parse(&id)?,
    })
}

fn evidence_finding(reference: u8, resource: &ResourceKey) -> Result<Finding, Box<dyn Error>> {
    evidence_finding_with_coverage(reference, resource, CoverageClass::Fresh, ReasonCode::None)
}

fn evidence_finding_with_coverage(
    reference: u8,
    resource: &ResourceKey,
    coverage_class: CoverageClass,
    reason_code: ReasonCode,
) -> Result<Finding, Box<dyn Error>> {
    let context = EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?;
    let envelope = Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
        context,
        coverage_class,
        reason_code,
        observed_at_ms: 1_735_689_600_000,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Gross { usd_micros: 1 },
    })?;
    let subject = resource.id.as_str().as_bytes();
    Ok(Finding::new(
        &inventory_assessment::evidence::fact::FindingInput {
            rule_id: b"aws.ec2.cost",
            rule_version: b"1",
            subject_key: subject,
            evidence_source: SOURCE,
            evidence_reference: EvidenceReference::from_bytes([reference; 32]),
            period: u64::from(reference) + 1,
            envelope,
        },
    )?)
}

fn finding(reference: u8) -> Result<Finding, Box<dyn Error>> {
    let context = EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?;
    let envelope = Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
        context,
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: 1_735_689_600_000,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Gross { usd_micros: 1 },
    })?;
    Ok(Finding::new(
        &inventory_assessment::evidence::fact::FindingInput {
            rule_id: b"aws.ec2.cost",
            rule_version: b"1",
            subject_key: b"i-0abc1234",
            evidence_source: SOURCE,
            evidence_reference: EvidenceReference::from_bytes([reference; 32]),
            period: u64::from(reference) + 1,
            envelope,
        },
    )?)
}

fn assessment<'a>(
    findings: &'a [&'a Finding],
    resources: &'a [ResourceKey],
    bindings: &'a [FindingResourceBinding<'a>],
) -> Result<inventory_assessment::evidence::view::AssessmentView<'a>, Box<dyn Error>> {
    assessment_with_status(findings, resources, bindings, SectionStatus::Complete)
}

fn assessment_with_status<'a>(
    findings: &'a [&'a Finding],
    resources: &'a [ResourceKey],
    bindings: &'a [FindingResourceBinding<'a>],
    status: SectionStatus,
) -> Result<inventory_assessment::evidence::view::AssessmentView<'a>, Box<dyn Error>> {
    let coverage: Vec<_> = resources
        .iter()
        .map(|key| ResourceCoverageEvidence::new(key, Eligibility::Eligible, true, SOURCE))
        .collect();
    let links: Vec<_> = resources.iter().map(|key| (key, SOURCE)).collect();
    let count = u32::try_from(resources.len())?;
    let mut builder = ViewBuilder::new();
    builder.add_section_with_finding_resources(
        SectionInput {
            id: "action-plan",
            status,
            findings,
            eligible_resources: ResourceDenominator::Known {
                eligible: count,
                observed: count,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &coverage,
            expected_scopes: ScopeDenominator::Known { expected: 0 },
            scope_outcomes: &[],
            source_links: &links,
            scope_explanations: &[],
            observed_at_ms: 1,
        },
        bindings,
    )?;
    Ok(builder.finish())
}

#[test]
fn public_projection_and_consumer_preserve_finding_id_urgency_and_day() -> Result<(), Box<dyn Error>>
{
    let finding = finding(1)?;
    let findings = [&finding];
    let resource = resource()?;
    let resources = [resource.clone()];
    let bindings = [FindingResourceBinding::new(&finding, &resource)];
    let view = assessment(&findings, &resources, &bindings)?;
    let schedule = [ActionScheduleInput::new(
        finding.stable_id(),
        &resource,
        Some(ActionUrgency::High),
        Some(60),
    )];

    let plan = ActionPlan::from_view(&view, &schedule)?;
    let report = ActionPlanReport::from_view(&view, &schedule)?;
    let [report_first, report_second, report_third] = report.windows();
    assert_eq!(
        [
            (report_first.start_day(), report_first.end_day()),
            (report_second.start_day(), report_second.end_day()),
            (report_third.start_day(), report_third.end_day()),
        ],
        [(0, 30), (31, 60), (61, 90)]
    );
    assert!(report_first.actions().is_empty());
    let [reported] = report_second.actions() else {
        return Err("consumer did not expose the window action".into());
    };
    assert_eq!(reported.finding_id(), finding.stable_id());
    assert_eq!(reported.urgency(), ActionUrgency::High);
    assert_eq!(reported.day(), 60);
    assert_eq!(reported.next_action(), NextAction::Assess);
    assert!(report_third.actions().is_empty());
    assert!(!report.requires_review());
    let [first, second, third] = plan.windows();
    assert_eq!(
        [
            (first.start_day(), first.end_day()),
            (second.start_day(), second.end_day()),
            (third.start_day(), third.end_day()),
        ],
        [(0, 30), (31, 60), (61, 90)]
    );
    assert!(first.actions().is_empty());
    assert!(third.actions().is_empty());
    assert!(plan.unprioritized().is_empty());
    let [action] = second.actions() else {
        return Err("scheduled finding did not reach its day window".into());
    };
    assert_eq!(action.finding_id(), finding.stable_id());
    assert_eq!(action.resource(), &resource);
    assert_eq!(action.urgency(), Some(ActionUrgency::High));
    assert_eq!(action.day(), Some(60));
    assert_eq!(action.rank(), 1);
    Ok(())
}

#[test]
fn missing_urgency_is_explicit_and_rejected_schedule_cannot_replace_a_valid_result()
-> Result<(), Box<dyn Error>> {
    let finding = finding(2)?;
    let findings = [&finding];
    let resource = resource()?;
    let resources = [resource.clone()];
    let bindings = [FindingResourceBinding::new(&finding, &resource)];
    let view = assessment(&findings, &resources, &bindings)?;
    let accepted_schedule = [ActionScheduleInput::new(
        finding.stable_id(),
        &resource,
        Some(ActionUrgency::Critical),
        Some(30),
    )];
    let accepted = ActionPlan::from_view(&view, &accepted_schedule)?;
    let report = ActionPlanReport::from_view(&view, &accepted_schedule)?;
    let [first, _, _] = accepted.windows();
    assert_eq!(first.actions().len(), 1);
    let [report_first, _, _] = report.windows();
    let [accepted_report_action] = report_first.actions() else {
        return Err("consumer did not publish the accepted action before adverse input".into());
    };
    assert_eq!(accepted_report_action.finding_id(), finding.stable_id());
    assert_eq!(accepted_report_action.urgency(), ActionUrgency::Critical);
    assert_eq!(accepted_report_action.day(), 30);

    let incomplete_schedule = [ActionScheduleInput::new(
        finding.stable_id(),
        &resource,
        None,
        Some(30),
    )];
    let adverse = ActionPlan::from_view(&view, &incomplete_schedule)?;
    let adverse_report = ActionPlanReport::from_view(&view, &incomplete_schedule)?;
    assert!(adverse_report.requires_review());
    assert!(
        adverse_report
            .windows()
            .iter()
            .all(|window| window.actions().is_empty())
    );
    assert_ne!(adverse_report, report);
    let [report_action] = adverse_report.unprioritized() else {
        return Err("consumer hid the missing-priority finding".into());
    };
    assert_eq!(report_action.finding_id(), finding.stable_id());
    assert_eq!(report_action.urgency(), None);
    assert_eq!(report_action.day(), Some(30));
    assert_eq!(report_action.next_action(), NextAction::Assess);
    assert_eq!(
        report_action.finding_id(),
        accepted_report_action.finding_id()
    );
    let [next_first, second, third] = adverse.windows();
    assert!(next_first.actions().is_empty());
    assert!(second.actions().is_empty());
    assert!(third.actions().is_empty());
    let [unprioritized] = adverse.unprioritized() else {
        return Err("missing-priority finding was silently omitted".into());
    };
    assert_eq!(unprioritized.finding_id(), finding.stable_id());
    assert_eq!(unprioritized.resource(), &resource);
    assert_eq!(unprioritized.urgency(), None);
    assert_eq!(unprioritized.day(), Some(30));
    assert_eq!(unprioritized.next_action(), NextAction::Assess);

    let absent_schedule_resource = ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("eu-west-1")?,
        kind: Kind::parse("AWS::EC2::Instance")?,
        id: ResourceId::parse("i-0abc1234")?,
    };
    let invalid_schedule = [ActionScheduleInput::new(
        finding.stable_id(),
        &absent_schedule_resource,
        Some(ActionUrgency::Low),
        Some(75),
    )];
    assert_eq!(
        ActionPlan::from_view(&view, &invalid_schedule),
        Err(ActionPlanError::UnknownFinding {
            finding_id: finding.stable_id(),
        })
    );
    assert!(ActionPlanReport::from_view(&view, &invalid_schedule).is_err());
    let replay = ActionPlan::from_view(&view, &accepted_schedule)?;
    let report_recovery = ActionPlanReport::from_view(&view, &accepted_schedule)?;
    assert_eq!(report_recovery, report);
    let [recovered_first, _, _] = report_recovery.windows();
    let [recovered_action] = recovered_first.actions() else {
        return Err("valid action was not restored after rejected input".into());
    };
    assert_eq!(recovered_action.finding_id(), finding.stable_id());
    assert_eq!(recovered_action.next_action(), NextAction::Assess);
    assert!(!report_recovery.requires_review());
    assert_eq!(replay, accepted);
    Ok(())
}

fn assert_boundary_projection(
    plan: &ActionPlan<'_>,
    report: &ActionPlanReport,
    schedules: &[ActionScheduleInput<'_>],
) -> Result<(), Box<dyn Error>> {
    let [first, second, third] = plan.windows();
    assert_eq!(
        [
            first.actions().len(),
            second.actions().len(),
            third.actions().len()
        ],
        [3, 3, 3]
    );
    let [outside] = plan.unprioritized() else {
        return Err("day-91 action was omitted".into());
    };
    assert_eq!(outside.day(), Some(91));
    let Some(outside_schedule) = schedules
        .iter()
        .find(|schedule| schedule.finding_id() == outside.finding_id())
    else {
        return Err("unprioritized action did not retain its source finding".into());
    };
    assert_eq!(outside_schedule.day(), Some(91));
    assert_eq!(outside_schedule.urgency(), Some(ActionUrgency::Critical));
    let Some(reported_outside) = report.unprioritized().first() else {
        return Err("consumer omitted the day-91 action summary".into());
    };
    let [report_first, report_second, report_third] = report.windows();
    assert_eq!(
        [
            (report_first.start_day(), report_first.end_day()),
            (report_second.start_day(), report_second.end_day()),
            (report_third.start_day(), report_third.end_day()),
        ],
        [(0, 30), (31, 60), (61, 90)]
    );
    assert_eq!(reported_outside.finding_id(), outside.finding_id());
    assert_eq!(reported_outside.urgency(), Some(ActionUrgency::Critical));
    assert_eq!(reported_outside.day(), Some(91));
    for ((window, report_window), expected_days) in plan
        .windows()
        .iter()
        .zip(report.windows())
        .zip([[0_u16, 29, 30], [31, 59, 60], [61, 89, 90]])
    {
        assert_eq!(window.actions().len(), expected_days.len());
        assert_eq!(report_window.actions().len(), expected_days.len());
        for ((action, reported), expected_day) in window
            .actions()
            .iter()
            .zip(report_window.actions())
            .zip(expected_days)
        {
            assert_eq!(action.day(), Some(expected_day));
            assert_eq!(action.urgency(), Some(ActionUrgency::Critical));
            assert_eq!(action.finding_id(), reported.finding_id());
            assert_eq!(reported.urgency(), ActionUrgency::Critical);
            assert_eq!(reported.day(), expected_day);
            let Some(source) = schedules
                .iter()
                .find(|schedule| schedule.finding_id() == action.finding_id())
            else {
                return Err("action did not retain its source finding identity".into());
            };
            assert_eq!(source.day(), Some(expected_day));
            assert_eq!(source.urgency(), Some(ActionUrgency::Critical));
        }
    }
    Ok(())
}

#[test]
fn day_boundaries_and_adjacent_days_map_to_their_declared_windows() -> Result<(), Box<dyn Error>> {
    let days = [0_u16, 29, 30, 31, 59, 60, 61, 89, 90, 91];
    let resources: Vec<_> = (1_u8..=10).map(resource_for).collect::<Result<_, _>>()?;
    assert_eq!(resources.len(), days.len());
    let findings: Vec<_> = resources
        .iter()
        .enumerate()
        .map(|(index, resource)| evidence_finding(u8::try_from(index + 1)?, resource))
        .collect::<Result<_, _>>()?;
    let finding_refs: Vec<_> = findings.iter().collect();
    let bindings: Vec<_> = findings
        .iter()
        .zip(&resources)
        .map(|(finding, resource)| FindingResourceBinding::new(finding, resource))
        .collect();
    let view = assessment(&finding_refs, &resources, &bindings)?;
    let schedules: Vec<_> = findings
        .iter()
        .zip(&resources)
        .zip(days)
        .map(|((finding, resource), day)| {
            ActionScheduleInput::new(
                finding.stable_id(),
                resource,
                Some(ActionUrgency::Critical),
                Some(day),
            )
        })
        .collect();
    let plan = ActionPlan::from_view(&view, &schedules)?;
    let report = ActionPlanReport::from_view(&view, &schedules)?;
    assert_boundary_projection(&plan, &report, &schedules)?;
    Ok(())
}

#[test]
fn missing_day_is_unprioritized_even_when_urgency_is_supplied() -> Result<(), Box<dyn Error>> {
    let finding = finding(12)?;
    let findings = [&finding];
    let resource = resource()?;
    let resources = [resource.clone()];
    let bindings = [FindingResourceBinding::new(&finding, &resource)];
    let view = assessment(&findings, &resources, &bindings)?;
    let schedule = [ActionScheduleInput::new(
        finding.stable_id(),
        &resource,
        Some(ActionUrgency::High),
        None,
    )];
    let plan = ActionPlan::from_view(&view, &schedule)?;
    assert!(
        plan.windows()
            .iter()
            .all(|window| window.actions().is_empty())
    );
    let Some(action) = plan.unprioritized().first() else {
        return Err("missing-date finding was silently omitted".into());
    };
    assert_eq!(action.finding_id(), finding.stable_id());
    assert_eq!(action.urgency(), Some(ActionUrgency::High));
    assert_eq!(action.day(), None);
    Ok(())
}

#[test]
fn unresolved_finding_requires_review_and_recovery_reclassifies_action()
-> Result<(), Box<dyn Error>> {
    let resource = resource()?;
    let unresolved = evidence_finding_with_coverage(
        32,
        &resource,
        CoverageClass::Partial,
        ReasonCode::PartialCoverage,
    )?;
    let findings = [&unresolved];
    let resources = [resource.clone()];
    let bindings = [FindingResourceBinding::new(&unresolved, &resource)];
    let view = assessment_with_status(&findings, &resources, &bindings, SectionStatus::Partial)?;
    let schedule = [ActionScheduleInput::new(
        unresolved.stable_id(),
        &resource,
        Some(ActionUrgency::High),
        Some(31),
    )];
    assert_collect_missing_is_reviewed(&view, &schedule, unresolved.stable_id())?;

    let recovered = finding(32)?;
    assert_eq!(recovered.stable_id(), unresolved.stable_id());
    let recovered_findings = [&recovered];
    let recovered_bindings = [FindingResourceBinding::new(&recovered, &resource)];
    let recovered_view = assessment(&recovered_findings, &resources, &recovered_bindings)?;
    let recovered_schedule = [ActionScheduleInput::new(
        recovered.stable_id(),
        &resource,
        Some(ActionUrgency::High),
        Some(31),
    )];
    assert_recovered_action_is_assessable(
        &recovered_view,
        &recovered_schedule,
        recovered.stable_id(),
    )
}

fn assert_collect_missing_is_reviewed(
    view: &inventory_assessment::evidence::view::AssessmentView<'_>,
    schedule: &[ActionScheduleInput<'_>],
    expected_id: inventory_assessment::evidence::fact::StableId,
) -> Result<(), Box<dyn Error>> {
    let plan = ActionPlan::from_view(view, schedule)?;
    let [_, second, _] = plan.windows();
    let [planned] = second.actions() else {
        return Err("resolved date but incomplete evidence lost scheduled finding".into());
    };
    assert_eq!(planned.next_action(), NextAction::CollectMissing);
    assert!(plan.unprioritized().is_empty());
    let report = ActionPlanReport::from_view(view, schedule)?;
    let [_, report_second, _] = report.windows();
    let [reported] = report_second.actions() else {
        return Err("consumer omitted evidence-incomplete scheduled action".into());
    };
    assert_eq!(reported.finding_id(), expected_id);
    assert_eq!(reported.urgency(), ActionUrgency::High);
    assert_eq!(reported.day(), 31);
    assert_eq!(reported.next_action(), NextAction::CollectMissing);
    assert!(report.requires_review());
    assert!(report.unprioritized().is_empty());
    Ok(())
}

fn assert_recovered_action_is_assessable(
    view: &inventory_assessment::evidence::view::AssessmentView<'_>,
    schedule: &[ActionScheduleInput<'_>],
    expected_id: inventory_assessment::evidence::fact::StableId,
) -> Result<(), Box<dyn Error>> {
    let plan = ActionPlan::from_view(view, schedule)?;
    let [_, second, _] = plan.windows();
    let [action] = second.actions() else {
        return Err("resolved evidence failed to recover its scheduled action".into());
    };
    assert_eq!(action.finding_id(), expected_id);
    assert_eq!(action.next_action(), NextAction::Assess);
    let report = ActionPlanReport::from_view(view, schedule)?;
    let [_, report_second, _] = report.windows();
    let [reported] = report_second.actions() else {
        return Err("consumer omitted recovered action".into());
    };
    assert_eq!(reported.finding_id(), expected_id);
    assert_eq!(reported.urgency(), ActionUrgency::High);
    assert_eq!(reported.day(), 31);
    assert_eq!(reported.next_action(), NextAction::Assess);
    assert!(!report.requires_review());
    Ok(())
}

#[test]
fn empty_findings_return_three_empty_fixed_windows() -> Result<(), Box<dyn Error>> {
    let view = ViewBuilder::new().finish();
    let plan = ActionPlan::from_view(&view, &[])?;
    let report = ActionPlanReport::from_view(&view, &[])?;
    assert!(
        report
            .windows()
            .iter()
            .all(|window| window.actions().is_empty())
    );
    assert!(!report.requires_review());
    assert!(
        plan.windows()
            .iter()
            .zip([(0, 30), (31, 60), (61, 90)])
            .all(|(window, expected)| (window.start_day(), window.end_day()) == expected)
    );
    assert!(
        plan.windows()
            .iter()
            .all(|window| window.actions().is_empty())
    );
    assert!(plan.unprioritized().is_empty());
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 96,
        rng_seed: RngSeed::Fixed(0xA1_05),
        ..ProptestConfig::default()
    })]

    #[test]
    fn any_supplied_day_and_urgency_are_projected_once_or_unprioritized(
        day in prop::option::of(0_u16..=120),
        urgency_present in any::<bool>(),
    ) {
        let finding = finding(13).map_err(|error| TestCaseError::fail(error.to_string()))?;
        let findings = [&finding];
        let resources = [resource().map_err(|error| TestCaseError::fail(error.to_string()))?];
        let resource = resources.first().ok_or_else(|| TestCaseError::fail("missing resource"))?;
        let bindings = [FindingResourceBinding::new(&finding, resource)];
        let view = assessment(&findings, &resources, &bindings)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let urgency = urgency_present.then_some(ActionUrgency::Medium);
        let schedule = [ActionScheduleInput::new(finding.stable_id(), resource, urgency, day)];
        let plan = ActionPlan::from_view(&view, &schedule)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let expected_window = match (urgency, day) {
            (Some(_), Some(0..=30)) => Some(0),
            (Some(_), Some(31..=60)) => Some(1),
            (Some(_), Some(61..=90)) => Some(2),
            _ => None,
        };
        let report = ActionPlanReport::from_view(&view, &schedule)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        if let Some(index) = expected_window {
            let Some(window) = report.windows().get(index) else {
                return Err(TestCaseError::fail("missing report window"));
            };
            let Some(action) = window.actions().first() else {
                return Err(TestCaseError::fail("missing report action"));
            };
            prop_assert_eq!(action.finding_id(), finding.stable_id());
            prop_assert_eq!(action.urgency(), ActionUrgency::Medium);
            prop_assert_eq!(action.day(), day.ok_or_else(|| TestCaseError::fail("scheduled action lost its day"))?);
        }
        for (index, window) in plan.windows().iter().enumerate() {
            prop_assert_eq!(window.actions().len(), usize::from(expected_window == Some(index)));
            if expected_window == Some(index) {
                let action = window.actions().first().ok_or_else(|| TestCaseError::fail("missing window action"))?;
                prop_assert_eq!(action.finding_id(), finding.stable_id());
                prop_assert_eq!(action.urgency(), urgency);
                prop_assert_eq!(action.day(), day);
            }
        }
        prop_assert_eq!(plan.unprioritized().len(), usize::from(expected_window.is_none()));
        prop_assert_eq!(report.unprioritized().len(), usize::from(expected_window.is_none()));
        if expected_window.is_none() {
            let action = plan.unprioritized().first().ok_or_else(|| TestCaseError::fail("missing unprioritized action"))?;
            prop_assert_eq!(action.finding_id(), finding.stable_id());
            prop_assert_eq!(action.urgency(), urgency);
            prop_assert_eq!(action.day(), day);
            let reported = report.unprioritized().first().ok_or_else(|| TestCaseError::fail("missing unprioritized report entry"))?;
            prop_assert_eq!(reported.finding_id(), finding.stable_id());
            prop_assert_eq!(reported.urgency(), urgency);
            prop_assert_eq!(reported.day(), day);
            prop_assert!(report.requires_review());
        } else {
            prop_assert!(!report.requires_review());
        }
    }
}
