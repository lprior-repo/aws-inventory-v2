use super::{ActionPlan, ActionPlanError, ActionScheduleInput, ActionUrgency};
use crate::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use crate::evidence::view::{
    AssessmentView, FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator,
    ScopeDenominator, SectionInput, SectionStatus, ViewBuilder,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use std::error::Error;

const SOURCE: &[u8] = b"cur://aws/action-plan";

fn finding(reference: u8) -> Result<Finding, Box<dyn Error>> {
    let context = EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?;
    let envelope = Envelope::new(&crate::evidence::fact::EnvelopeInput {
        context,
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: 1_735_689_600_000,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Gross { usd_micros: 1 },
    })?;
    Ok(Finding::new(&crate::evidence::fact::FindingInput {
        rule_id: b"aws.ec2.cost",
        rule_version: b"1",
        subject_key: b"i-0abc1234",
        evidence_source: SOURCE,
        evidence_reference: EvidenceReference::from_bytes([reference; 32]),
        period: u64::from(reference) + 1,
        envelope,
    })?)
}

fn resource() -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::EC2::Instance")?,
        id: ResourceId::parse("i-0abc1234")?,
    })
}

fn view<'a>(
    findings: &'a [&'a Finding],
    resources: &'a [ResourceKey],
    bindings: &'a [FindingResourceBinding<'a>],
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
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
            status: SectionStatus::Complete,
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
fn windows_are_fixed_and_unprioritized_items_preserve_source_identity() -> Result<(), Box<dyn Error>>
{
    let finding = finding(1)?;
    let findings = [&finding];
    let resources = [resource()?];
    let bindings = [FindingResourceBinding::new(&finding, &resources[0])];
    let assessment = view(&findings, &resources, &bindings)?;
    let schedules = [ActionScheduleInput::new(
        finding.stable_id(),
        &resources[0],
        None,
        Some(31),
    )];

    let plan = ActionPlan::from_view(&assessment, &schedules)?;
    let [first, second, third] = plan.windows();
    assert_eq!(
        [
            (first.start_day(), first.end_day()),
            (second.start_day(), second.end_day()),
            (third.start_day(), third.end_day()),
        ],
        [(0, 30), (31, 60), (61, 90)]
    );
    assert!(
        plan.windows()
            .iter()
            .all(|window| window.actions().is_empty())
    );
    let [action] = plan.unprioritized() else {
        return Err("unprioritized finding was omitted".into());
    };
    assert_eq!(action.finding_id(), finding.stable_id());
    assert_eq!(action.resource(), &resources[0]);
    assert_eq!(action.urgency(), None);
    assert_eq!(action.day(), Some(31));
    Ok(())
}

#[test]
fn invalid_schedule_rejection_does_not_reuse_or_partially_publish_a_previous_plan()
-> Result<(), Box<dyn Error>> {
    let finding = finding(2)?;
    let findings = [&finding];
    let resources = [resource()?];
    let bindings = [FindingResourceBinding::new(&finding, &resources[0])];
    let assessment = view(&findings, &resources, &bindings)?;
    let accepted_schedule = [ActionScheduleInput::new(
        finding.stable_id(),
        &resources[0],
        Some(ActionUrgency::High),
        Some(60),
    )];
    let accepted = ActionPlan::from_view(&assessment, &accepted_schedule)?;
    let [_, second, _] = accepted.windows();
    assert_eq!(second.actions().len(), 1);

    let other_resource = ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("eu-west-1")?,
        kind: Kind::parse("AWS::EC2::Instance")?,
        id: ResourceId::parse("i-0abc1234")?,
    };
    let rejected_schedule = [ActionScheduleInput::new(
        finding.stable_id(),
        &other_resource,
        Some(ActionUrgency::Critical),
        Some(1),
    )];
    assert_eq!(
        ActionPlan::from_view(&assessment, &rejected_schedule),
        Err(ActionPlanError::UnknownFinding {
            finding_id: finding.stable_id(),
        })
    );

    let replay = ActionPlan::from_view(&assessment, &accepted_schedule)?;
    assert_eq!(replay, accepted);
    let [_, next_second, _] = replay.windows();
    let [action] = next_second.actions() else {
        return Err("replayed finding was missing".into());
    };
    assert_eq!(action.finding_id(), finding.stable_id());
    Ok(())
}
