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

use inventory_assessment::evidence::e01::{
    AbsenceEvidence, FieldCoverage, ScopeCoverageSource, SubjectFieldSource,
};
use inventory_assessment::evidence::e04::{
    AgeEvidence, AgePolicy, FindingReason, FindingStatus, HoldReason, ResourceEligibility,
    ResourceInput, ScopeEvidence, TagEvidence, compile_intake,
};
use inventory_assessment::evidence::e06::{
    MAX_RULES, RegistryError, RuleCheck, RuleDefinition, RuleRegistry, RuleSkipReason,
    SelectionError, evaluate, evaluate_selected,
};
use inventory_assessment::evidence::estate::{EstateDisposition, EstateReason, EstateRecord};
use inventory_core::inventory::{
    AccountId, Kind, OperationId, Region, ResourceId, ResourceKey, ScopeKey, ScopeOutcome,
    ServiceId, TagCoverage, TagObservation,
};
use std::error::Error;

fn resource(id: &str) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("aws::ec2::instance")?,
        id: ResourceId::parse(id)?,
    })
}

fn scope() -> Result<ScopeKey, Box<dyn Error>> {
    scope_for("DescribeInstances")
}

fn scope_for(operation: &str) -> Result<ScopeKey, Box<dyn Error>> {
    Ok(ScopeKey::new(
        AccountId::parse("123456789012")?,
        Region::parse("us-east-1")?,
        ServiceId::parse("ec2")?,
        OperationId::parse(operation)?,
        None,
    )?)
}

fn intake<'a>(
    keys: &'a [ResourceKey],
    source: &'a ScopeKey,
    scopes: &'a [ScopeEvidence<'a>],
    eligibility: ResourceEligibility,
) -> Result<inventory_assessment::evidence::e04::IntakePlan<'a>, Box<dyn Error>> {
    let resources = keys
        .iter()
        .map(|key| ResourceInput {
            key,
            eligibility,
            age: AgeEvidence {
                created_at_ms: Some(0),
                evaluated_at_ms: 100_000_000,
            },
            source_scope: source,
            tags: TagEvidence::NotApplicable,
            absence: None,
            maximum_field_age_ms: 86_400_000,
        })
        .collect::<Vec<_>>();
    Ok(compile_intake(
        AgePolicy::new(0)?,
        &resources,
        &[],
        &[],
        scopes,
    )?)
}

fn subject_input<'a>(
    key: &'a ResourceKey,
    source: &'a ScopeKey,
    created_at_ms: i64,
) -> ResourceInput<'a> {
    ResourceInput {
        key,
        eligibility: ResourceEligibility::Eligible,
        age: AgeEvidence {
            created_at_ms: Some(created_at_ms),
            evaluated_at_ms: 100,
        },
        source_scope: source,
        tags: TagEvidence::NotApplicable,
        absence: None,
        maximum_field_age_ms: 100,
    }
}

#[test]
fn two_rules_share_the_single_sorted_intake_fact() -> Result<(), Box<dyn Error>> {
    let first = resource("i-00000000000000001")?;
    let second = resource("i-00000000000000002")?;
    let keys = [second, first];
    let source = scope()?;
    let scopes = [ScopeEvidence {
        scope: &source,
        outcome: ScopeOutcome::Complete,
    }];
    let facts = intake(&keys, &source, &scopes, ResourceEligibility::Eligible)?;
    let definitions = [
        RuleDefinition::new("selected", "1", RuleCheck::SelectedEligible)?,
        RuleDefinition::new(
            "eligible",
            "1",
            RuleCheck::EligibilityIs(ResourceEligibility::Eligible),
        )?,
    ];
    let registry = RuleRegistry::new(&definitions)?;
    let results = evaluate(&registry, &facts)?;

    assert_eq!(results.facts(), 2);
    assert_eq!(
        results
            .rules()
            .iter()
            .map(|rule| rule.rule_id())
            .collect::<Vec<_>>(),
        ["eligible", "selected"]
    );
    let first_rule = results.rule("eligible").ok_or("eligible rule absent")?;
    let second_rule = results.rule("selected").ok_or("selected rule absent")?;
    assert_eq!(first_rule.coverage().findings(), 2);
    assert_eq!(second_rule.coverage().findings(), 2);
    let first_finding = first_rule
        .findings()
        .first()
        .ok_or("eligible fact absent")?;
    let second_finding = second_rule
        .findings()
        .first()
        .ok_or("selected fact absent")?;
    assert_eq!(first_finding.fact().key.id.as_str(), "i-00000000000000001");
    assert_eq!(second_finding.fact().key.id.as_str(), "i-00000000000000001");
    assert!(first_finding.shares_fact_with(second_finding));
    assert_eq!(first_finding.fact().status, FindingStatus::SelectedEligible);
    assert_eq!(first_finding.rule_version(), "1");
    assert_eq!(
        first_finding.check(),
        RuleCheck::EligibilityIs(ResourceEligibility::Eligible)
    );
    assert_eq!(second_finding.check(), RuleCheck::SelectedEligible);
    Ok(())
}

#[test]
fn empty_intake_and_empty_registry_publish_exact_zero_coverage() -> Result<(), Box<dyn Error>> {
    let keys: [ResourceKey; 0] = [];
    let source = scope()?;
    let scopes = [ScopeEvidence {
        scope: &source,
        outcome: ScopeOutcome::Complete,
    }];
    let facts = intake(&keys, &source, &scopes, ResourceEligibility::Eligible)?;
    let definition = RuleDefinition::new("empty", "1", RuleCheck::AnySelected)?;
    let definitions = [definition];
    let registry = RuleRegistry::new(&definitions)?;
    let result = evaluate(&registry, &facts)?;
    let rule = result.rule("empty").ok_or("empty rule absent")?;
    assert_eq!(result.facts(), 0);
    assert_eq!(rule.coverage().facts(), 0);
    assert_eq!(rule.coverage().findings(), 0);
    assert_eq!(rule.coverage().skipped(), 0);
    assert_eq!(rule.coverage().not_matched(), 0);
    assert!(rule.findings().is_empty());
    assert_eq!(rule.coverage().evaluated(), 0);
    assert!(rule.skips().is_empty());

    let empty_definitions: [RuleDefinition<'_>; 0] = [];
    let empty_registry = RuleRegistry::new(&empty_definitions)?;
    let empty = evaluate(&empty_registry, &facts)?;
    assert_eq!(empty.facts(), 0);
    assert!(empty.rules().is_empty());
    Ok(())
}

#[test]
fn suppressed_intake_fact_is_reported_as_a_typed_rule_skip() -> Result<(), Box<dyn Error>> {
    let key = resource("i-00000000000000001")?;
    let source = scope()?;
    let tags = TagObservation::new(
        key.clone(),
        TagCoverage::Complete,
        vec![inventory_core::inventory::Tag::new(
            "inventory:suppress",
            "approved",
        )?],
    )?;
    let resources = [ResourceInput {
        key: &key,
        eligibility: ResourceEligibility::Eligible,
        age: AgeEvidence {
            created_at_ms: Some(1),
            evaluated_at_ms: 100,
        },
        source_scope: &source,
        tags: TagEvidence::Observed(&tags),
        absence: None,
        maximum_field_age_ms: 100,
    }];
    let suppressions = [inventory_assessment::evidence::e04::SuppressionAllowance {
        tag_key: "inventory:suppress",
        tag_value: "approved",
        reason: "maintenance",
        expires_at_ms: None,
    }];
    let scopes = [ScopeEvidence {
        scope: &source,
        outcome: ScopeOutcome::Complete,
    }];
    let facts = compile_intake(AgePolicy::new(0)?, &resources, &[], &suppressions, &scopes)?;
    let definition = RuleDefinition::new("selected", "1", RuleCheck::AnySelected)?;
    let definitions = [definition];
    let registry = RuleRegistry::new(&definitions)?;
    let result = evaluate(&registry, &facts)?;
    let rule = result.rule("selected").ok_or("selected rule absent")?;
    let skip = rule.skips().first().ok_or("suppressed fact skip absent")?;
    assert_eq!(rule.findings().len(), 0);
    assert_eq!(rule.coverage().skipped(), 1);
    assert_eq!(
        skip.reason(),
        RuleSkipReason::Suppressed(FindingReason::Suppression("maintenance"))
    );
    assert_eq!(skip.fact().status, FindingStatus::Suppressed);
    Ok(())
}

#[test]
fn held_intake_fact_is_reported_as_a_typed_rule_skip() -> Result<(), Box<dyn Error>> {
    let key = resource("i-00000000000000001")?;
    let source = scope()?;
    let scopes = [ScopeEvidence {
        scope: &source,
        outcome: ScopeOutcome::Complete,
    }];
    let resources = [ResourceInput {
        key: &key,
        eligibility: ResourceEligibility::Eligible,
        age: AgeEvidence {
            created_at_ms: Some(100),
            evaluated_at_ms: 100,
        },
        source_scope: &source,
        tags: TagEvidence::NotApplicable,
        absence: None,
        maximum_field_age_ms: 0,
    }];
    let facts = compile_intake(AgePolicy::new(1)?, &resources, &[], &[], &scopes)?;
    let definition = RuleDefinition::new("selected", "1", RuleCheck::AnySelected)?;
    let definitions = [definition];
    let registry = RuleRegistry::new(&definitions)?;
    let result = evaluate(&registry, &facts)?;
    let rule = result.rule("selected").ok_or("selected rule absent")?;
    let skip = rule.skips().first().ok_or("held fact skip absent")?;
    assert_eq!(rule.findings().len(), 0);
    assert_eq!(rule.coverage().skipped(), 1);
    assert_eq!(
        skip.reason(),
        RuleSkipReason::Held(FindingReason::Age(HoldReason::WithinGracePeriod))
    );
    assert_eq!(skip.fact().status, FindingStatus::Held);
    Ok(())
}

#[test]
fn unknown_missing_scope_is_skipped_after_valid_run_without_stale_findings()
-> Result<(), Box<dyn Error>> {
    let key = resource("i-00000000000000001")?;
    let keys = [key];
    let source = scope()?;
    let complete = [ScopeEvidence {
        scope: &source,
        outcome: ScopeOutcome::Complete,
    }];
    let good_facts = intake(&keys, &source, &complete, ResourceEligibility::Eligible)?;
    let missing_facts = intake(&keys, &source, &[], ResourceEligibility::Eligible)?;
    let definitions = [
        RuleDefinition::new(
            "eligible",
            "1",
            RuleCheck::EligibilityIs(ResourceEligibility::Eligible),
        )?,
        RuleDefinition::new("selected", "1", RuleCheck::SelectedEligible)?,
    ];
    let registry = RuleRegistry::new(&definitions)?;
    let good = evaluate(&registry, &good_facts)?;
    let adverse = evaluate(&registry, &missing_facts)?;

    assert_eq!(
        good.rule("eligible")
            .ok_or("eligible rule absent")?
            .findings()
            .len(),
        1
    );
    assert_eq!(adverse.rules().len(), 2);
    let source_fact = missing_facts
        .findings()
        .first()
        .ok_or("missing-scope intake fact absent")?;
    for rule in adverse.rules() {
        assert_eq!(rule.findings().len(), 0);
        assert_eq!(rule.coverage().findings(), 0);
        assert_eq!(rule.coverage().skipped(), 1);
        let skip = rule.skips().first().ok_or("missing-scope skip absent")?;
        assert_eq!(
            skip.reason(),
            RuleSkipReason::UnknownEvidence(FindingReason::MissingScope)
        );
        assert_eq!(skip.fact().status, FindingStatus::Unknown);
        assert!(std::ptr::eq(skip.fact(), source_fact));
        assert!(rule.not_matched().is_empty());
    }
    Ok(())
}

#[derive(Clone, Copy)]
struct BoundaryCase {
    status: Option<FindingStatus>,
    identity_matches: bool,
    eligible_count: usize,
    selected_count: usize,
    skipped_count: usize,
    absence_skip: Option<inventory_assessment::evidence::e01::AbsenceReason>,
    missing_scope_skip: bool,
    shared_fact: bool,
}

fn absence_case<'a>(
    key: &'a ResourceKey,
    source: &'a ScopeKey,
    tag_coverage: TagCoverage,
    field_coverage: FieldCoverage,
    include_scope: bool,
) -> Result<BoundaryCase, Box<dyn Error>> {
    let tags = TagObservation::new(key.clone(), tag_coverage, Vec::new())?;
    let deployment = EstateRecord {
        account: key.account.as_str().to_owned(),
        region: key.region.as_str().to_owned(),
        kind: key.kind.as_str().to_owned(),
        id: key.id.as_str().to_owned(),
        disposition: EstateDisposition::Deployed,
        reason: EstateReason::OwnerCreated,
        exclusion: None,
        evidence: Default::default(),
    };
    let stored = inventory_read::model::StoredTagObservation {
        coverage: tags.coverage(),
        observed_at_ms: 9_900,
        last_complete_at_ms: (field_coverage == FieldCoverage::Complete).then_some(9_900),
        sweep_id: "aie06-fixture".to_owned(),
        scope_key: Some(inventory_core::inventory::page_charge::encode_scope_key(
            source,
        )?),
    };
    let field = SubjectFieldSource::from_stored(key, source, &tags, &stored)
        .map_err(|_| "valid stored tag provenance rejected")?;
    let fields = [field];
    let scope_source = ScopeCoverageSource::new(
        source,
        ScopeOutcome::Complete,
        "aie06-fixture",
        9_900,
        Some(9_900),
    )
    .map_err(|_| "valid scope coverage fixture rejected")?;
    let absence = AbsenceEvidence {
        resource: key,
        deployment: Some(&deployment),
        field_sources: &fields,
        scope_source: Some(&scope_source),
    };
    let complete_scopes = [ScopeEvidence {
        scope: source,
        outcome: ScopeOutcome::Complete,
    }];
    let scopes: &[ScopeEvidence<'_>] = if include_scope { &complete_scopes } else { &[] };
    let resources = [ResourceInput {
        key,
        eligibility: ResourceEligibility::Eligible,
        age: AgeEvidence {
            created_at_ms: Some(1),
            evaluated_at_ms: 10_000,
        },
        source_scope: source,
        tags: TagEvidence::Observed(&tags),
        absence: Some(&absence),
        maximum_field_age_ms: 500,
    }];
    let plan = compile_intake(AgePolicy::new(0)?, &resources, &[], &[], &scopes)?;
    summarize_rules(key, &plan)
}

fn summarize_rules(
    key: &ResourceKey,
    plan: &inventory_assessment::evidence::e04::IntakePlan<'_>,
) -> Result<BoundaryCase, Box<dyn Error>> {
    let definitions = [
        RuleDefinition::new(
            "eligible",
            "1",
            RuleCheck::EligibilityIs(ResourceEligibility::Eligible),
        )?,
        RuleDefinition::new("selected", "1", RuleCheck::SelectedEligible)?,
        RuleDefinition::new("any-selected", "1", RuleCheck::AnySelected)?,
    ];
    let registry = RuleRegistry::new(&definitions)?;
    let results = evaluate(&registry, plan)?;
    let eligible = results.rule("eligible").ok_or("eligible rule missing")?;
    let selected = results.rule("selected").ok_or("selected rule missing")?;
    let any_selected = results
        .rule("any-selected")
        .ok_or("any-selected rule missing")?;
    let status = plan.finding_for(key).map(|finding| finding.status);
    let identity_matches = eligible
        .findings()
        .first()
        .is_some_and(|finding| finding.fact().key == key);
    let absence_skip = eligible
        .skips()
        .first()
        .and_then(|skip| match skip.reason() {
            RuleSkipReason::UnknownEvidence(FindingReason::Deployment(reason)) => Some(reason),
            RuleSkipReason::Held(_)
            | RuleSkipReason::Suppressed(_)
            | RuleSkipReason::UnknownEvidence(_) => None,
        });
    let missing_scope_skip = eligible
        .skips()
        .iter()
        .any(|skip| skip.reason() == RuleSkipReason::UnknownEvidence(FindingReason::MissingScope));
    let shared_fact = eligible
        .findings()
        .first()
        .zip(selected.findings().first())
        .is_some_and(|(left, right)| left.shares_fact_with(right));
    if eligible.findings().is_empty() {
        assert!(any_selected.findings().is_empty());
    }
    Ok(BoundaryCase {
        status,
        identity_matches,
        eligible_count: eligible.findings().len(),
        selected_count: selected.findings().len(),
        skipped_count: eligible.coverage().skipped(),
        absence_skip,
        missing_scope_skip,
        shared_fact,
    })
}

#[test]
fn e01_permit_is_shared_and_partial_source_skips_then_recovers() -> Result<(), Box<dyn Error>> {
    let key = resource("i-00000000000000001")?;
    let source = scope()?;
    let accepted = absence_case(
        &key,
        &source,
        TagCoverage::Complete,
        FieldCoverage::Complete,
        true,
    )?;
    assert_eq!(accepted.status, Some(FindingStatus::SelectedEligible));
    assert!(accepted.identity_matches);
    assert_eq!((accepted.eligible_count, accepted.selected_count), (1, 1));
    assert_eq!(accepted.skipped_count, 0);
    assert!(accepted.shared_fact);

    let missing_scope = absence_case(
        &key,
        &source,
        TagCoverage::Complete,
        FieldCoverage::Complete,
        false,
    )?;
    assert_eq!(missing_scope.status, Some(FindingStatus::Unknown));
    assert_eq!(
        (missing_scope.eligible_count, missing_scope.selected_count),
        (0, 0)
    );
    assert_eq!(missing_scope.skipped_count, 1);
    assert_eq!(missing_scope.absence_skip, None);
    assert!(missing_scope.missing_scope_skip);
    let recovered = absence_case(
        &key,
        &source,
        TagCoverage::Complete,
        FieldCoverage::Complete,
        true,
    )?;
    assert_eq!(recovered.status, Some(FindingStatus::SelectedEligible));
    assert!(recovered.shared_fact);

    let adverse = absence_case(
        &key,
        &source,
        TagCoverage::Partial,
        FieldCoverage::Partial,
        true,
    )?;
    assert_eq!(adverse.status, Some(FindingStatus::Unknown));
    assert_eq!((adverse.eligible_count, adverse.selected_count), (0, 0));
    assert_eq!(adverse.skipped_count, 1);
    assert_eq!(
        adverse.absence_skip,
        Some(inventory_assessment::evidence::e01::AbsenceReason::PartialField)
    );
    let recovered_after_partial = absence_case(
        &key,
        &source,
        TagCoverage::Complete,
        FieldCoverage::Complete,
        true,
    )?;
    assert_eq!(
        recovered_after_partial.status,
        Some(FindingStatus::SelectedEligible)
    );
    assert!(recovered_after_partial.identity_matches);
    assert_eq!(
        (
            recovered_after_partial.eligible_count,
            recovered_after_partial.selected_count
        ),
        (1, 1)
    );
    assert_eq!(recovered_after_partial.skipped_count, 0);
    assert!(recovered_after_partial.absence_skip.is_none());
    assert!(recovered_after_partial.shared_fact);
    Ok(())
}

#[test]
fn held_and_unknown_subjects_are_not_reported_as_evaluated_negatives() -> Result<(), Box<dyn Error>>
{
    let held = resource("i-00000000000000002")?;
    let unknown = resource("i-00000000000000003")?;
    let selected = resource("i-00000000000000001")?;
    let held_source = scope_for("DescribeVolumes")?;
    let unknown_source = scope_for("DescribeSnapshots")?;
    let selected_source = scope()?;
    let resources = [
        {
            let mut input = subject_input(&held, &held_source, 100);
            input.age = AgeEvidence {
                created_at_ms: Some(100),
                evaluated_at_ms: 100,
            };
            input
        },
        subject_input(&unknown, &unknown_source, 1),
        subject_input(&selected, &selected_source, 1),
    ];
    let scopes = [
        ScopeEvidence {
            scope: &held_source,
            outcome: ScopeOutcome::Complete,
        },
        ScopeEvidence {
            scope: &selected_source,
            outcome: ScopeOutcome::Complete,
        },
    ];
    let facts = compile_intake(AgePolicy::new(1)?, &resources, &[], &[], &scopes)?;
    let definitions = [RuleDefinition::new(
        "eligible-only",
        "2",
        RuleCheck::EligibilityIs(ResourceEligibility::Eligible),
    )?];
    let registry = RuleRegistry::new(&definitions)?;
    let result = evaluate(&registry, &facts)?;
    let rule = result.rule("eligible-only").ok_or("rule missing")?;
    let held_skip = rule
        .skips()
        .iter()
        .find(|skip| skip.fact().key == &held)
        .ok_or("held skip missing")?;
    let unknown_skip = rule
        .skips()
        .iter()
        .find(|skip| skip.fact().key == &unknown)
        .ok_or("unknown skip missing")?;

    assert_eq!(rule.findings().len(), 1);
    assert_eq!(
        rule.findings().first().map(|finding| finding.fact().key),
        Some(&selected)
    );
    assert!(rule.not_matched().is_empty());
    assert_eq!(
        (
            rule.coverage().facts(),
            rule.coverage().evaluated(),
            rule.coverage().skipped()
        ),
        (3, 1, 2)
    );
    assert!(matches!(held_skip.reason(), RuleSkipReason::Held(_)));
    assert!(matches!(
        unknown_skip.reason(),
        RuleSkipReason::UnknownEvidence(_)
    ));
    Ok(())
}

#[test]
fn selected_pack_evaluation_filters_by_id_and_recovers_after_adverse_input()
-> Result<(), Box<dyn Error>> {
    let keys = [resource("i-00000000000000001")?];
    let key = keys.first().ok_or("resource key missing")?;
    let source = scope()?;
    let complete = [ScopeEvidence {
        scope: &source,
        outcome: ScopeOutcome::Complete,
    }];
    let valid_facts = intake(&keys, &source, &complete, ResourceEligibility::Eligible)?;
    let missing_facts = intake(&keys, &source, &[], ResourceEligibility::Eligible)?;
    let definitions = [
        RuleDefinition::new(
            "eligible",
            "1",
            RuleCheck::EligibilityIs(ResourceEligibility::Eligible),
        )?,
        RuleDefinition::new("selected", "2", RuleCheck::SelectedEligible)?,
        RuleDefinition::new("unselected", "3", RuleCheck::SelectedDefault)?,
    ];
    let registry = RuleRegistry::new(&definitions)?;
    let eligible_definition = registry
        .rule("eligible")
        .ok_or("eligible definition absent")?;
    let selected_definition = registry
        .rule("selected")
        .ok_or("selected definition absent")?;
    let selection = registry.select(&["selected", "eligible"])?;
    assert_eq!(
        selection.rule_ids().collect::<Vec<_>>(),
        ["eligible", "selected"]
    );
    let unselected = registry
        .rule("unselected")
        .ok_or("unselected rule absent")?;
    assert_eq!(selection.len() + 1, registry.len());
    assert!(!selection.rule_ids().any(|id| id == unselected.id()));

    let valid = evaluate_selected(&selection, &valid_facts)?;
    assert_eq!(valid.facts(), 1);
    assert_eq!(
        valid
            .rules()
            .iter()
            .map(|rule| rule.rule_id())
            .collect::<Vec<_>>(),
        ["eligible", "selected"]
    );
    assert!(valid.rule("unselected").is_none());
    for (id, definition) in [
        ("eligible", eligible_definition),
        ("selected", selected_definition),
    ] {
        let rule = valid.rule(id).ok_or("selected rule result missing")?;
        assert_eq!(rule.rule_version(), definition.version());
        assert_eq!(rule.check(), definition.check());
        assert_eq!(rule.coverage().findings(), 1);
        assert_eq!(rule.coverage().skipped(), 0);
        assert_eq!(
            rule.findings()
                .first()
                .ok_or("selected fact missing")?
                .fact()
                .key,
            key
        );
    }
    let eligible_fact = valid
        .rule("eligible")
        .and_then(|rule| rule.findings().first())
        .ok_or("eligible selected fact missing")?;
    let selected_fact = valid
        .rule("selected")
        .and_then(|rule| rule.findings().first())
        .ok_or("selected rule fact missing")?;
    assert!(eligible_fact.shares_fact_with(selected_fact));

    let source_fact = missing_facts
        .findings()
        .first()
        .ok_or("missing-scope fact absent")?;
    let adverse = evaluate_selected(&selection, &missing_facts)?;
    assert_eq!(adverse.facts(), 1);
    for rule in adverse.rules() {
        assert_eq!(rule.findings().len(), 0);
        assert_eq!(rule.coverage().findings(), 0);
        assert_eq!(rule.coverage().skipped(), 1);
        assert!(rule.not_matched().is_empty());
        let skip = rule.skips().first().ok_or("missing-scope skip absent")?;
        assert_eq!(
            skip.reason(),
            RuleSkipReason::UnknownEvidence(FindingReason::MissingScope)
        );
        assert!(std::ptr::eq(skip.fact(), source_fact));
    }

    let before_rejections = evaluate_selected(&selection, &valid_facts)?;
    assert_eq!(
        registry.select(&["selected", "selected"]).err(),
        Some(SelectionError::DuplicateSelectionId)
    );
    assert_eq!(
        registry.select(&["not-registered"]).err(),
        Some(SelectionError::UnknownRuleId)
    );
    assert_eq!(
        before_rejections
            .rules()
            .iter()
            .map(|rule| rule.coverage().findings())
            .collect::<Vec<_>>(),
        [1, 1]
    );
    let recovered = evaluate_selected(&selection, &valid_facts)?;
    assert_eq!(
        recovered
            .rules()
            .iter()
            .map(|rule| rule.coverage().findings())
            .collect::<Vec<_>>(),
        [1, 1]
    );
    assert!(recovered.rules().iter().all(|rule| rule.skips().is_empty()));
    Ok(())
}

#[test]
fn selected_pack_duplicate_valid_id_beyond_registry_size_is_duplicate_error()
-> Result<(), Box<dyn Error>> {
    let definition = RuleDefinition::new("only", "1", RuleCheck::AnySelected)?;
    let definitions = [definition];
    let registry = RuleRegistry::new(&definitions)?;
    assert_eq!(
        registry.select(&["only", "only"]).err(),
        Some(SelectionError::DuplicateSelectionId)
    );
    Ok(())
}

#[test]
fn selected_empty_pack_returns_an_empty_report_without_selecting_all() -> Result<(), Box<dyn Error>>
{
    let key = resource("i-00000000000000001")?;
    let keys = [key];
    let source = scope()?;
    let scopes = [ScopeEvidence {
        scope: &source,
        outcome: ScopeOutcome::Complete,
    }];
    let facts = intake(&keys, &source, &scopes, ResourceEligibility::Eligible)?;
    let definitions = [RuleDefinition::new(
        "configured",
        "1",
        RuleCheck::AnySelected,
    )?];
    let registry = RuleRegistry::new(&definitions)?;
    let selection = registry.select(&[])?;
    let report = evaluate_selected(&selection, &facts)?;
    assert_eq!(selection.len(), 0);
    assert!(selection.is_empty());
    assert_eq!(report.facts(), 1);
    assert!(report.rules().is_empty());
    assert!(report.rule("configured").is_none());
    Ok(())
}

#[test]
fn selected_subject_nonmatch_has_stable_identity_and_eligibility() -> Result<(), Box<dyn Error>> {
    let eligible = resource("i-00000000000000001")?;
    let default = resource("i-00000000000000002")?;
    let keys = [&eligible, &default];
    let source = scope()?;
    let scopes = [ScopeEvidence {
        scope: &source,
        outcome: ScopeOutcome::Complete,
    }];
    let resources = keys
        .iter()
        .enumerate()
        .map(|(index, key)| ResourceInput {
            key: *key,
            eligibility: if index == 0 {
                ResourceEligibility::Eligible
            } else {
                ResourceEligibility::Default
            },
            age: AgeEvidence {
                created_at_ms: Some(1),
                evaluated_at_ms: 100,
            },
            source_scope: &source,
            tags: TagEvidence::NotApplicable,
            absence: None,
            maximum_field_age_ms: 100,
        })
        .collect::<Vec<_>>();
    let facts = compile_intake(AgePolicy::new(0)?, &resources, &[], &[], &scopes)?;
    let rules = [RuleDefinition::new(
        "eligible-only",
        "2",
        RuleCheck::SelectedEligible,
    )?];
    let registry = RuleRegistry::new(&rules)?;
    let result = evaluate(&registry, &facts)?;
    let rule = result.rule("eligible-only").ok_or("rule missing")?;

    assert_eq!(rule.findings().len(), 1);
    assert_eq!(rule.not_matched().len(), 1);
    let selected_finding = rule.findings().first().ok_or("eligible finding missing")?;
    assert_eq!(
        rule.coverage().findings() + rule.coverage().not_matched(),
        rule.coverage().evaluated()
    );
    assert_eq!(selected_finding.fact().key, &eligible);
    let negative = rule
        .not_matched()
        .first()
        .ok_or("negative subject missing")?;
    assert_eq!(negative.rule_id(), "eligible-only");
    assert_eq!(negative.rule_version(), "2");
    assert_eq!(negative.check(), RuleCheck::SelectedEligible);
    assert_eq!(negative.subject_key(), &default);
    assert_eq!(negative.eligibility(), ResourceEligibility::Default);
    assert_eq!(negative.fact().status, FindingStatus::SelectedDefault);
    assert_eq!(rule.coverage().evaluated(), 2);
    assert_eq!(rule.coverage().skipped(), 0);
    Ok(())
}
#[test]
fn default_eligibility_and_selected_default_are_preserved_by_rule_evaluation()
-> Result<(), Box<dyn Error>> {
    let key = resource("i-00000000000000001")?;
    let keys = [key];
    let source = scope()?;
    let scopes = [ScopeEvidence {
        scope: &source,
        outcome: ScopeOutcome::Complete,
    }];
    let facts = intake(&keys, &source, &scopes, ResourceEligibility::Default)?;
    let definitions = [
        RuleDefinition::new(
            "default-eligible",
            "1",
            RuleCheck::EligibilityIs(ResourceEligibility::Default),
        )?,
        RuleDefinition::new("default-selected", "1", RuleCheck::SelectedDefault)?,
    ];
    let registry = RuleRegistry::new(&definitions)?;
    let results = evaluate(&registry, &facts)?;
    let eligible = results
        .rule("default-eligible")
        .ok_or("default eligibility rule absent")?;
    let selected = results
        .rule("default-selected")
        .ok_or("default selected rule absent")?;

    let eligible_finding = eligible
        .findings()
        .first()
        .ok_or("default eligibility finding absent")?;
    let selected_finding = selected
        .findings()
        .first()
        .ok_or("default selection finding absent")?;
    assert_eq!(eligible.findings().len(), 1);
    assert_eq!(selected.findings().len(), 1);
    assert_eq!(
        eligible_finding.fact().status,
        FindingStatus::SelectedDefault
    );
    assert_eq!(
        selected_finding.fact().eligibility,
        ResourceEligibility::Default
    );
    assert!(eligible_finding.shares_fact_with(selected_finding));
    Ok(())
}

#[test]
fn maximum_registry_publishes_bounded_results_without_reordering_facts()
-> Result<(), Box<dyn Error>> {
    let key = resource("i-00000000000000001")?;
    let keys = [key];
    let source = scope()?;
    let scopes = [ScopeEvidence {
        scope: &source,
        outcome: ScopeOutcome::Complete,
    }];
    let facts = intake(&keys, &source, &scopes, ResourceEligibility::Eligible)?;
    let ids = (0..MAX_RULES)
        .map(|index| format!("rule-{index}"))
        .collect::<Vec<_>>();
    let definitions = ids
        .iter()
        .map(|id| RuleDefinition::new(id, "1", RuleCheck::AnySelected))
        .collect::<Result<Vec<_>, _>>()?;
    let registry = RuleRegistry::new(&definitions)?;
    let ids_iter = ids.iter().map(String::as_str).collect::<Vec<_>>();
    let selection = registry.select(&ids_iter)?;
    assert_eq!(selection.len(), MAX_RULES);
    assert_eq!(
        registry.select(&ids_iter[..MAX_RULES - 1])?.len(),
        MAX_RULES - 1
    );
    let too_many = vec!["rule-0"; MAX_RULES + 1];
    assert_eq!(
        registry.select(&too_many).err(),
        Some(SelectionError::TooManySelected { maximum: MAX_RULES })
    );
    let result = evaluate_selected(&selection, &facts)?;
    assert_eq!(result.rules().len(), MAX_RULES);
    assert_eq!(result.facts(), 1);
    Ok(())
}

#[test]
fn duplicates_and_malformed_ids_reject_registry_before_results_exist() -> Result<(), Box<dyn Error>>
{
    let first = RuleDefinition::new("duplicate", "1", RuleCheck::AnySelected)?;
    let second = RuleDefinition::new("duplicate", "2", RuleCheck::SelectedEligible)?;
    let duplicate = [first, second];
    assert_eq!(
        RuleRegistry::new(&duplicate).err(),
        Some(RegistryError::DuplicateRuleId)
    );
    assert_eq!(
        RuleDefinition::new(" padded", "1", RuleCheck::AnySelected).err(),
        Some(RegistryError::InvalidRuleId)
    );
    assert_eq!(
        RuleDefinition::new("empty-version", "", RuleCheck::AnySelected).err(),
        Some(RegistryError::InvalidRuleVersion)
    );

    let ids = (0..=MAX_RULES)
        .map(|index| format!("rule-{index}"))
        .collect::<Vec<_>>();
    let too_many = ids
        .iter()
        .map(|id| RuleDefinition::new(id, "1", RuleCheck::AnySelected))
        .collect::<Result<Vec<_>, _>>()?;
    assert_eq!(
        RuleRegistry::new(&too_many).err(),
        Some(RegistryError::TooManyRules { maximum: MAX_RULES })
    );
    Ok(())
}
