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

use inventory_assessment::evidence::{
    e01::{
        AbsenceDecision, AbsenceEvidence, AbsenceReason, FieldCoverage, FieldIdentity,
        FreshnessWindow, ItemPresence, ScopeCoverageSource, SubjectFieldSource,
        classify_item_absence,
    },
    e04::{
        AgeEvidence, AgePolicy, FindingReason, FindingStatus, ResourceEligibility, ResourceInput,
        ScopeEvidence, TagEvidence, compile_intake,
    },
    estate::{EstateDisposition, EstateReason, EstateRecord},
};
use inventory_core::inventory::{
    AccountId, Kind, OperationId, Region, ResourceId, ResourceKey, ScopeKey, ScopeOutcome,
    ServiceId, TagCoverage, TagObservation,
};

fn resource(id: &str) -> ResourceKey {
    ResourceKey {
        account: AccountId::parse("123456789012").expect("account"),
        region: Region::parse("us-east-1").expect("region"),
        kind: Kind::parse("aws::ec2::instance").expect("kind"),
        id: ResourceId::parse(id).expect("id"),
    }
}

fn scope() -> ScopeKey {
    ScopeKey::new(
        AccountId::parse("123456789012").expect("account"),
        Region::parse("us-east-1").expect("region"),
        ServiceId::parse("ec2").expect("service"),
        OperationId::parse("DescribeInstances").expect("operation"),
        None,
    )
    .expect("scope")
}

fn deployment(key: &ResourceKey, disposition: EstateDisposition) -> EstateRecord {
    EstateRecord {
        account: key.account.as_str().to_owned(),
        region: key.region.as_str().to_owned(),
        kind: key.kind.as_str().to_owned(),
        id: key.id.as_str().to_owned(),
        disposition,
        reason: EstateReason::OwnerCreated,
        exclusion: None,
        evidence: Default::default(),
    }
}

fn tags(key: &ResourceKey, coverage: TagCoverage) -> TagObservation {
    TagObservation::new(key.clone(), coverage, Vec::new()).expect("tags")
}

fn source<'a>(
    key: &'a ResourceKey,
    scope: &'a ScopeKey,
    observation: &'a TagObservation,
    coverage: FieldCoverage,
    observed_at_ms: i64,
) -> SubjectFieldSource<'a> {
    let stored = inventory_read::model::StoredTagObservation {
        coverage: observation.coverage(),
        observed_at_ms,
        last_complete_at_ms: (coverage == FieldCoverage::Complete).then_some(observed_at_ms),
        sweep_id: "sweep-1".to_owned(),
        scope_key: inventory_core::inventory::page_charge::encode_scope_key(scope).ok(),
    };
    SubjectFieldSource::from_stored(key, scope, observation, &stored).expect("stored tag evidence")
}

fn scope_source<'a>(
    scope: &'a ScopeKey,
    outcome: ScopeOutcome,
    observed_at_ms: i64,
    last_complete_at_ms: Option<i64>,
) -> ScopeCoverageSource<'a> {
    ScopeCoverageSource::new(
        scope,
        outcome,
        "sweep-1",
        observed_at_ms,
        last_complete_at_ms,
    )
    .expect("scope evidence")
}

fn scope_source_with_sweep<'a>(
    scope: &'a ScopeKey,
    outcome: ScopeOutcome,
    sweep_id: &'a str,
) -> ScopeCoverageSource<'a> {
    ScopeCoverageSource::new(scope, outcome, sweep_id, 9_900, Some(9_900)).expect("scope evidence")
}

fn input<'a>(
    key: &'a ResourceKey,
    scope: &'a ScopeKey,
    observation: &'a TagObservation,
    absence: Option<&'a AbsenceEvidence<'a>>,
) -> ResourceInput<'a> {
    ResourceInput {
        key,
        eligibility: ResourceEligibility::Eligible,
        age: AgeEvidence {
            created_at_ms: Some(1),
            evaluated_at_ms: 10_000,
        },
        source_scope: scope,
        tags: TagEvidence::Observed(observation),
        absence,
        maximum_field_age_ms: 500,
    }
}

fn evaluate<'a>(
    row: ResourceInput<'a>,
    scopes: &[ScopeEvidence<'a>],
) -> inventory_assessment::evidence::e04::IntakePlan<'a> {
    compile_intake(AgePolicy::new(0).expect("policy"), &[row], &[], &[], scopes).expect("intake")
}

fn status<'a>(
    plan: &'a inventory_assessment::evidence::e04::IntakePlan<'a>,
    key: &ResourceKey,
) -> Option<(FindingStatus, FindingReason<'a>)> {
    plan.finding_for(key)
        .map(|finding| (finding.status, finding.reason))
}

#[test]
fn complete_empty_tags_require_deployed_identity_exact_fresh_field_and_scope_then_recover() {
    let key = resource("i-1234567890abcdef0");
    let operation = scope();
    let complete_scope = [ScopeEvidence {
        scope: &operation,
        outcome: ScopeOutcome::Complete,
    }];
    let empty = tags(&key, TagCoverage::Complete);
    let deployed = deployment(&key, EstateDisposition::Deployed);
    let accepted_source = source(&key, &operation, &empty, FieldCoverage::Complete, 9_900);
    let accepted_sources = [accepted_source];
    let accepted_scope_source =
        scope_source(&operation, ScopeOutcome::Complete, 9_900, Some(9_900));
    let accepted_authority = AbsenceEvidence {
        resource: &key,
        deployment: Some(&deployed),
        field_sources: &accepted_sources,
        scope_source: Some(&accepted_scope_source),
    };

    let accepted = evaluate(
        input(&key, &operation, &empty, Some(&accepted_authority)),
        &complete_scope,
    );
    assert_eq!(
        status(&accepted, &key),
        Some((FindingStatus::SelectedEligible, FindingReason::None))
    );

    let partial = tags(&key, TagCoverage::Partial);
    let partial_source = source(&key, &operation, &partial, FieldCoverage::Partial, 9_900);
    let partial_sources = [partial_source];
    let partial_authority = AbsenceEvidence {
        field_sources: &partial_sources,
        ..accepted_authority
    };
    let adverse = evaluate(
        input(&key, &operation, &partial, Some(&partial_authority)),
        &complete_scope,
    );
    assert_eq!(
        status(&adverse, &key),
        Some((
            FindingStatus::Unknown,
            FindingReason::Deployment(AbsenceReason::PartialField)
        ))
    );
    assert_eq!(adverse.findings().len(), 1);

    let recovered = evaluate(
        input(&key, &operation, &empty, Some(&accepted_authority)),
        &complete_scope,
    );
    assert_eq!(
        status(&recovered, &key),
        Some((FindingStatus::SelectedEligible, FindingReason::None))
    );
}

#[test]
fn absent_field_and_scope_provenance_fail_closed_and_recover_with_a_matching_sweep() {
    let key = resource("i-1234567890abcdef0");
    let operation = scope();
    let empty = tags(&key, TagCoverage::Complete);
    let deployed = deployment(&key, EstateDisposition::Deployed);
    let complete = [ScopeEvidence {
        scope: &operation,
        outcome: ScopeOutcome::Complete,
    }];
    let stored = inventory_read::model::StoredTagObservation {
        coverage: TagCoverage::Complete,
        observed_at_ms: 9_900,
        last_complete_at_ms: Some(9_900),
        sweep_id: String::new(),
        scope_key: None,
    };
    let unbound_field = SubjectFieldSource::from_stored(&key, &operation, &empty, &stored)
        .expect("unbound metadata still creates a conservative evidence object");
    let unbound_fields = [unbound_field];
    let unbound_scope = scope_source_with_sweep(&operation, ScopeOutcome::Complete, "sweep-a");
    let unbound_authority = AbsenceEvidence {
        resource: &key,
        deployment: Some(&deployed),
        field_sources: &unbound_fields,
        scope_source: Some(&unbound_scope),
    };
    let unbound_plan = evaluate(
        input(&key, &operation, &empty, Some(&unbound_authority)),
        &complete,
    );
    assert_eq!(
        status(&unbound_plan, &key),
        Some((
            FindingStatus::Unknown,
            FindingReason::Deployment(AbsenceReason::UnboundObservation)
        ))
    );
    let bound = inventory_read::model::StoredTagObservation {
        sweep_id: "sweep-a".into(),
        scope_key: inventory_core::inventory::page_charge::encode_scope_key(&operation).ok(),
        ..stored
    };
    let field = SubjectFieldSource::from_stored(&key, &operation, &empty, &bound)
        .expect("valid source provenance");
    let fields = [field];
    let wrong_scope = scope_source_with_sweep(&operation, ScopeOutcome::Complete, "sweep-b");
    let wrong_authority = AbsenceEvidence {
        resource: &key,
        deployment: Some(&deployed),
        field_sources: &fields,
        scope_source: Some(&wrong_scope),
    };
    let denied = evaluate(
        input(&key, &operation, &empty, Some(&wrong_authority)),
        &complete,
    );
    assert_eq!(
        status(&denied, &key),
        Some((
            FindingStatus::Unknown,
            FindingReason::Deployment(AbsenceReason::SweepMismatch)
        ))
    );
    let matching_scope = scope_source_with_sweep(&operation, ScopeOutcome::Complete, "sweep-a");
    let accepted = AbsenceEvidence {
        scope_source: Some(&matching_scope),
        ..wrong_authority
    };
    let recovered = evaluate(input(&key, &operation, &empty, Some(&accepted)), &complete);
    assert_eq!(
        status(&recovered, &key),
        Some((FindingStatus::SelectedEligible, FindingReason::None))
    );

    let other_scope = ScopeKey::new(
        key.account.clone(),
        key.region.clone(),
        ServiceId::parse("ec2").expect("service"),
        OperationId::parse("DescribeVolumes").expect("operation"),
        None,
    )
    .expect("other scope");
    let wrong_scope_bytes = inventory_core::inventory::page_charge::encode_scope_key(&other_scope)
        .expect("other scope encoding");
    let wrong_binding = inventory_read::model::StoredTagObservation {
        scope_key: Some(wrong_scope_bytes),
        ..bound
    };
    let wrong_binding_field =
        SubjectFieldSource::from_stored(&key, &operation, &empty, &wrong_binding)
            .expect("stored observation retains independent provenance for validation");
    let wrong_binding_fields = [wrong_binding_field];
    let wrong_binding_authority = AbsenceEvidence {
        field_sources: &wrong_binding_fields,
        scope_source: Some(&matching_scope),
        ..accepted
    };
    let wrong_binding_plan = evaluate(
        input(&key, &operation, &empty, Some(&wrong_binding_authority)),
        &complete,
    );
    assert_eq!(
        status(&wrong_binding_plan, &key),
        Some((
            FindingStatus::Unknown,
            FindingReason::Deployment(AbsenceReason::ScopeMismatch)
        ))
    );
}

#[test]
fn valid_row_remains_independent_when_an_adverse_row_follows() {
    let key = resource("i-1234567890abcdef0");
    let adverse_key = resource("i-abcdef01234567890");
    let operation = scope();
    let empty = tags(&key, TagCoverage::Complete);
    let adverse_observation = tags(&adverse_key, TagCoverage::Partial);
    let deployed = deployment(&key, EstateDisposition::Deployed);
    let adverse_deployment = deployment(&adverse_key, EstateDisposition::Deployed);
    let field = source(&key, &operation, &empty, FieldCoverage::Complete, 9_900);
    let fields = [field];
    let scope_authority = scope_source(&operation, ScopeOutcome::Complete, 9_900, Some(9_900));
    let authority = AbsenceEvidence {
        resource: &key,
        deployment: Some(&deployed),
        field_sources: &fields,
        scope_source: Some(&scope_authority),
    };
    let adverse_field = source(
        &adverse_key,
        &operation,
        &adverse_observation,
        FieldCoverage::Partial,
        9_900,
    );
    let adverse_fields = [adverse_field];
    let adverse_authority = AbsenceEvidence {
        resource: &adverse_key,
        deployment: Some(&adverse_deployment),
        field_sources: &adverse_fields,
        scope_source: Some(&scope_authority),
    };
    let rows = [
        input(&key, &operation, &empty, Some(&authority)),
        input(
            &adverse_key,
            &operation,
            &adverse_observation,
            Some(&adverse_authority),
        ),
    ];
    let complete = [ScopeEvidence {
        scope: &operation,
        outcome: ScopeOutcome::Complete,
    }];
    let plan = compile_intake(
        AgePolicy::new(0).expect("policy"),
        &rows,
        &[],
        &[],
        &complete,
    )
    .expect("intake sequence");
    assert_eq!(
        status(&plan, &key),
        Some((FindingStatus::SelectedEligible, FindingReason::None))
    );
    assert_eq!(
        status(&plan, &adverse_key),
        Some((
            FindingStatus::Unknown,
            FindingReason::Deployment(AbsenceReason::PartialField)
        ))
    );
}

#[test]
fn absence_rejects_unknown_and_failed_scope_field_evidence() {
    let key = resource("i-1234567890abcdef0");
    let operation = scope();
    let empty = tags(&key, TagCoverage::Complete);
    let deployed = deployment(&key, EstateDisposition::Deployed);
    let fresh_source = source(&key, &operation, &empty, FieldCoverage::Complete, 9_900);
    let fresh_sources = [fresh_source];
    let fresh_scope_source = scope_source(&operation, ScopeOutcome::Complete, 9_900, Some(9_900));
    let authority = AbsenceEvidence {
        resource: &key,
        deployment: Some(&deployed),
        field_sources: &fresh_sources,
        scope_source: Some(&fresh_scope_source),
    };
    let complete = [ScopeEvidence {
        scope: &operation,
        outcome: ScopeOutcome::Complete,
    }];

    let no_authority = evaluate(input(&key, &operation, &empty, None), &complete);
    assert_eq!(
        status(&no_authority, &key),
        Some((
            FindingStatus::Unknown,
            FindingReason::Deployment(AbsenceReason::MissingDeployment)
        ))
    );

    let failed = [ScopeEvidence {
        scope: &operation,
        outcome: ScopeOutcome::Failed,
    }];
    let failed_scope = evaluate(input(&key, &operation, &empty, Some(&authority)), &failed);
    assert_eq!(
        status(&failed_scope, &key),
        Some((
            FindingStatus::Unknown,
            FindingReason::Scope(ScopeOutcome::Failed)
        ))
    );
    let partial = [ScopeEvidence {
        scope: &operation,
        outcome: ScopeOutcome::Partial,
    }];
    let partial_scope = evaluate(input(&key, &operation, &empty, Some(&authority)), &partial);
    assert_eq!(
        status(&partial_scope, &key),
        Some((
            FindingStatus::Unknown,
            FindingReason::Scope(ScopeOutcome::Partial)
        ))
    );

    let stale_source = source(&key, &operation, &empty, FieldCoverage::Complete, 1);
    let stale_sources = [stale_source];
    let stale_authority = AbsenceEvidence {
        field_sources: &stale_sources,
        ..authority
    };
    let stale = evaluate(
        input(&key, &operation, &empty, Some(&stale_authority)),
        &complete,
    );
    assert_eq!(
        status(&stale, &key),
        Some((
            FindingStatus::Unknown,
            FindingReason::Deployment(AbsenceReason::StaleField)
        ))
    );

    let failed_observation = tags(&key, TagCoverage::Failed);
    let failed_source = source(
        &key,
        &operation,
        &failed_observation,
        FieldCoverage::Failed,
        9_900,
    );
    let failed_sources = [failed_source];
    let failed_authority = AbsenceEvidence {
        field_sources: &failed_sources,
        ..authority
    };
    let failed_field = evaluate(
        input(
            &key,
            &operation,
            &failed_observation,
            Some(&failed_authority),
        ),
        &complete,
    );
    assert_eq!(
        status(&failed_field, &key),
        Some((
            FindingStatus::Unknown,
            FindingReason::Deployment(AbsenceReason::FailedField)
        ))
    );

    let mut wrong_field = fresh_source;
    wrong_field.field = FieldIdentity::Named("owner");
    let wrong_fields = [wrong_field];
    let wrong_field_authority = AbsenceEvidence {
        field_sources: &wrong_fields,
        ..authority
    };
    let wrong_field_plan = evaluate(
        input(&key, &operation, &empty, Some(&wrong_field_authority)),
        &complete,
    );
    assert_eq!(
        status(&wrong_field_plan, &key),
        Some((
            FindingStatus::Unknown,
            FindingReason::Deployment(AbsenceReason::FieldMismatch)
        ))
    );
}

#[test]
fn excluded_unknown_and_default_subjects_never_assert_absence() {
    let key = resource("i-1234567890abcdef0");
    let operation = scope();
    let empty = tags(&key, TagCoverage::Complete);
    let deployed = deployment(&key, EstateDisposition::Deployed);
    let source = source(&key, &operation, &empty, FieldCoverage::Complete, 9_900);
    let sources = [source];
    let scope_authority = scope_source(&operation, ScopeOutcome::Complete, 9_900, Some(9_900));
    let authority = AbsenceEvidence {
        resource: &key,
        deployment: Some(&deployed),
        field_sources: &sources,
        scope_source: Some(&scope_authority),
    };
    let complete = [ScopeEvidence {
        scope: &operation,
        outcome: ScopeOutcome::Complete,
    }];
    let excluded = deployment(&key, EstateDisposition::Excluded);
    let excluded_authority = AbsenceEvidence {
        deployment: Some(&excluded),
        ..authority
    };
    let excluded_plan = evaluate(
        input(&key, &operation, &empty, Some(&excluded_authority)),
        &complete,
    );
    assert_eq!(
        status(&excluded_plan, &key),
        Some((
            FindingStatus::Unknown,
            FindingReason::Deployment(AbsenceReason::ExcludedSubject)
        ))
    );

    for disposition in [EstateDisposition::Unknown, EstateDisposition::Unreadable] {
        let uncertain = deployment(&key, disposition);
        let uncertain_authority = AbsenceEvidence {
            deployment: Some(&uncertain),
            ..authority
        };
        let uncertain_plan = evaluate(
            input(&key, &operation, &empty, Some(&uncertain_authority)),
            &complete,
        );
        assert_eq!(
            status(&uncertain_plan, &key),
            Some((
                FindingStatus::Unknown,
                FindingReason::Deployment(AbsenceReason::UnknownDeployment)
            ))
        );
    }
    let default = ResourceInput {
        eligibility: ResourceEligibility::Default,
        ..input(&key, &operation, &empty, Some(&authority))
    };
    let default_plan = evaluate(default, &complete);
    assert_eq!(
        status(&default_plan, &key),
        Some((
            FindingStatus::Unknown,
            FindingReason::Deployment(AbsenceReason::IneligibleSubject)
        ))
    );
}

#[test]
fn absence_rejects_wrong_scope_and_subject_identity() {
    let key = resource("i-1234567890abcdef0");
    let operation = scope();
    let empty = tags(&key, TagCoverage::Complete);
    let deployed = deployment(&key, EstateDisposition::Deployed);
    let fresh_source = source(&key, &operation, &empty, FieldCoverage::Complete, 9_900);
    let sources = [fresh_source];
    let scope_authority = scope_source(&operation, ScopeOutcome::Complete, 9_900, Some(9_900));
    let authority = AbsenceEvidence {
        resource: &key,
        deployment: Some(&deployed),
        field_sources: &sources,
        scope_source: Some(&scope_authority),
    };
    let complete = [ScopeEvidence {
        scope: &operation,
        outcome: ScopeOutcome::Complete,
    }];
    let wrong_source_scope = ScopeKey::new(
        key.account.clone(),
        key.region.clone(),
        ServiceId::parse("ec2").expect("service"),
        OperationId::parse("DescribeVolumes").expect("operation"),
        None,
    )
    .expect("other operation scope");
    let source = source(
        &key,
        &wrong_source_scope,
        &empty,
        FieldCoverage::Complete,
        9_900,
    );
    let wrong_scope_sources = [source];
    let wrong_scope_authority = AbsenceEvidence {
        field_sources: &wrong_scope_sources,
        ..authority
    };
    let wrong_scope = evaluate(
        input(&key, &operation, &empty, Some(&wrong_scope_authority)),
        &complete,
    );
    assert_eq!(
        status(&wrong_scope, &key),
        Some((
            FindingStatus::Unknown,
            FindingReason::Deployment(AbsenceReason::ScopeMismatch)
        ))
    );

    let wrong_scope_source = scope_source(
        &wrong_source_scope,
        ScopeOutcome::Complete,
        9_900,
        Some(9_900),
    );
    let wrong_scope_coverage = AbsenceEvidence {
        scope_source: Some(&wrong_scope_source),
        ..authority
    };
    let mismatch = evaluate(
        input(&key, &operation, &empty, Some(&wrong_scope_coverage)),
        &complete,
    );
    assert_eq!(
        status(&mismatch, &key),
        Some((
            FindingStatus::Unknown,
            FindingReason::Deployment(AbsenceReason::ScopeMismatch)
        ))
    );

    let foreign_key = resource("i-abcdef01234567890");
    let mismatched_authority = AbsenceEvidence {
        resource: &foreign_key,
        ..authority
    };
    let identity_mismatch = evaluate(
        input(&key, &operation, &empty, Some(&mismatched_authority)),
        &complete,
    );
    assert_eq!(
        status(&identity_mismatch, &key),
        Some((
            FindingStatus::Unknown,
            FindingReason::Deployment(AbsenceReason::SubjectMismatch)
        ))
    );
}

#[test]
fn exact_complete_empty_field_is_distinct_from_partial_failed_and_unobserved() {
    let key = resource("i-1234567890abcdef0");
    let operation = scope();
    let complete = [ScopeEvidence {
        scope: &operation,
        outcome: ScopeOutcome::Complete,
    }];
    let complete_scope_source =
        scope_source(&operation, ScopeOutcome::Complete, 9_900, Some(9_900));
    let deployed = deployment(&key, EstateDisposition::Deployed);
    for (coverage, tag_coverage, expected) in [
        (
            FieldCoverage::Partial,
            TagCoverage::Partial,
            AbsenceReason::PartialField,
        ),
        (
            FieldCoverage::Failed,
            TagCoverage::Failed,
            AbsenceReason::FailedField,
        ),
        (
            FieldCoverage::Unobserved,
            TagCoverage::Unobserved,
            AbsenceReason::UnobservedField,
        ),
    ] {
        let observed = tags(&key, tag_coverage);
        let field = source(&key, &operation, &observed, coverage, 9_900);
        let fields = [field];
        let authority = AbsenceEvidence {
            resource: &key,
            deployment: Some(&deployed),
            field_sources: &fields,
            scope_source: Some(&complete_scope_source),
        };
        let plan = evaluate(
            input(&key, &operation, &observed, Some(&authority)),
            &complete,
        );
        assert_eq!(
            status(&plan, &key),
            Some((FindingStatus::Unknown, FindingReason::Deployment(expected)))
        );
    }

    let observed = tags(&key, TagCoverage::Complete);
    let field = source(&key, &operation, &observed, FieldCoverage::Complete, 9_900);
    let duplicate = [field, field];
    let authority = AbsenceEvidence {
        resource: &key,
        deployment: Some(&deployed),
        field_sources: &duplicate,
        scope_source: Some(&complete_scope_source),
    };
    let conflict = evaluate(
        input(&key, &operation, &observed, Some(&authority)),
        &complete,
    );
    assert_eq!(
        status(&conflict, &key),
        Some((
            FindingStatus::Unknown,
            FindingReason::Deployment(AbsenceReason::ConflictingFieldSources)
        ))
    );

    let wrong_subject = resource("i-abcdef01234567890");
    let mismatched_deployment = deployment(&wrong_subject, EstateDisposition::Deployed);
    let next_field = source(&key, &operation, &observed, FieldCoverage::Complete, 9_900);
    let fields = [next_field];
    let next_authority = AbsenceEvidence {
        resource: &key,
        deployment: Some(&mismatched_deployment),
        field_sources: &fields,
        scope_source: Some(&complete_scope_source),
    };
    let mismatch = evaluate(
        input(&key, &operation, &observed, Some(&next_authority)),
        &complete,
    );
    assert_eq!(
        status(&mismatch, &key),
        Some((
            FindingStatus::Unknown,
            FindingReason::Deployment(AbsenceReason::DeploymentMismatch)
        ))
    );

    let candidate_field = source(&key, &operation, &observed, FieldCoverage::Complete, 9_900);
    let next_fields = [candidate_field];
    let resource_authority = AbsenceEvidence {
        resource: &key,
        deployment: Some(&deployed),
        field_sources: &next_fields,
        scope_source: Some(&complete_scope_source),
    };
    let missing_scope = evaluate(
        input(&key, &operation, &observed, Some(&resource_authority)),
        &[],
    );
    assert_eq!(
        status(&missing_scope, &key),
        Some((FindingStatus::Unknown, FindingReason::MissingScope))
    );
}

#[test]
fn scope_observation_requires_fresh_complete_history() {
    let key = resource("i-1234567890abcdef0");
    let operation = scope();
    let observation = tags(&key, TagCoverage::Complete);
    let deployment = deployment(&key, EstateDisposition::Deployed);
    let field = source(
        &key,
        &operation,
        &observation,
        FieldCoverage::Complete,
        9_900,
    );
    let fields = [field];
    let complete_source = scope_source(&operation, ScopeOutcome::Complete, 9_900, Some(9_900));
    let authority = AbsenceEvidence {
        resource: &key,
        deployment: Some(&deployment),
        field_sources: &fields,
        scope_source: Some(&complete_source),
    };
    let scopes = [ScopeEvidence {
        scope: &operation,
        outcome: ScopeOutcome::Complete,
    }];

    let stale = scope_source(&operation, ScopeOutcome::Complete, 1, Some(1));
    let stale_authority = AbsenceEvidence {
        scope_source: Some(&stale),
        ..authority
    };
    let stale_plan = evaluate(
        input(&key, &operation, &observation, Some(&stale_authority)),
        &scopes,
    );
    assert_eq!(
        status(&stale_plan, &key),
        Some((
            FindingStatus::Unknown,
            FindingReason::Deployment(AbsenceReason::StaleField)
        ))
    );

    let recent_scope_stale_history =
        scope_source(&operation, ScopeOutcome::Complete, 9_999, Some(9_499));
    let stale_history_authority = AbsenceEvidence {
        scope_source: Some(&recent_scope_stale_history),
        ..authority
    };
    let stale_history_plan = evaluate(
        input(
            &key,
            &operation,
            &observation,
            Some(&stale_history_authority),
        ),
        &scopes,
    );
    assert_eq!(
        status(&stale_history_plan, &key),
        Some((
            FindingStatus::Unknown,
            FindingReason::Deployment(AbsenceReason::StaleField)
        ))
    );
    let recovered_plan = evaluate(
        input(&key, &operation, &observation, Some(&authority)),
        &scopes,
    );
    assert_eq!(
        status(&recovered_plan, &key),
        Some((FindingStatus::SelectedEligible, FindingReason::None))
    );

    let invalid = ScopeCoverageSource::new(
        &operation,
        ScopeOutcome::Complete,
        "sweep-1",
        9_800,
        Some(9_900),
    );
    assert_eq!(invalid, Err(AbsenceReason::InvalidTime));
    let missing_history = scope_source(&operation, ScopeOutcome::Complete, 9_900, None);
    let missing_authority = AbsenceEvidence {
        scope_source: Some(&missing_history),
        ..authority
    };
    let missing_plan = evaluate(
        input(&key, &operation, &observation, Some(&missing_authority)),
        &scopes,
    );
    assert_eq!(
        status(&missing_plan, &key),
        Some((
            FindingStatus::Unknown,
            FindingReason::Deployment(AbsenceReason::MissingScopeObservation)
        ))
    );

    let partial = scope_source(&operation, ScopeOutcome::Partial, 9_900, Some(9_800));
    let partial_authority = AbsenceEvidence {
        scope_source: Some(&partial),
        ..authority
    };
    let partial_plan = evaluate(
        input(&key, &operation, &observation, Some(&partial_authority)),
        &scopes,
    );
    assert_eq!(
        status(&partial_plan, &key),
        Some((
            FindingStatus::Unknown,
            FindingReason::Deployment(AbsenceReason::IncompleteScope(ScopeOutcome::Partial))
        ))
    );
}

#[test]
fn future_times_observation_mismatch_and_unrelated_sources_fail_closed() {
    let key = resource("i-1234567890abcdef0");
    let other = resource("i-abcdef01234567890");
    let operation = scope();
    let empty = tags(&key, TagCoverage::Complete);
    let deployed = deployment(&key, EstateDisposition::Deployed);
    let complete = [ScopeEvidence {
        scope: &operation,
        outcome: ScopeOutcome::Complete,
    }];
    let future_source = source(&key, &operation, &empty, FieldCoverage::Complete, 10_001);
    let future_sources = [future_source];
    let fresh_scope_source = scope_source(&operation, ScopeOutcome::Complete, 9_900, Some(9_900));
    let authority = AbsenceEvidence {
        resource: &key,
        deployment: Some(&deployed),
        field_sources: &future_sources,
        scope_source: Some(&fresh_scope_source),
    };
    let future = evaluate(input(&key, &operation, &empty, Some(&authority)), &complete);
    assert_eq!(
        status(&future, &key),
        Some((
            FindingStatus::Unknown,
            FindingReason::Deployment(AbsenceReason::StaleField)
        ))
    );

    let wrong_observation =
        TagObservation::dedicated(key.clone(), TagCoverage::Complete, Vec::new())
            .expect("dedicated tags");
    let mismatched_observation = evaluate(
        input(&key, &operation, &wrong_observation, Some(&authority)),
        &complete,
    );
    assert_eq!(
        status(&mismatched_observation, &key),
        Some((
            FindingStatus::Unknown,
            FindingReason::Deployment(AbsenceReason::ObservationMismatch)
        ))
    );

    let wrong_source = source(&other, &operation, &empty, FieldCoverage::Complete, 9_900);
    let unrelated_sources = [wrong_source];
    let unrelated_authority = AbsenceEvidence {
        field_sources: &unrelated_sources,
        ..authority
    };
    let unrelated = evaluate(
        input(&key, &operation, &empty, Some(&unrelated_authority)),
        &complete,
    );
    assert_eq!(
        status(&unrelated, &key),
        Some((
            FindingStatus::Unknown,
            FindingReason::Deployment(AbsenceReason::UnrelatedFieldSource)
        ))
    );

    let mixed_sources = [future_source, wrong_source];
    let mixed_authority = AbsenceEvidence {
        field_sources: &mixed_sources,
        ..authority
    };
    let mixed = evaluate(
        input(&key, &operation, &empty, Some(&mixed_authority)),
        &complete,
    );
    assert_eq!(
        status(&mixed, &key),
        Some((
            FindingStatus::Unknown,
            FindingReason::Deployment(AbsenceReason::UnrelatedFieldSource)
        ))
    );
}

#[test]
fn item_absence_requires_current_complete_scope_and_absent_resource() {
    let key = resource("i-1234567890abcdef0");
    let operation = scope();
    let freshness = FreshnessWindow::new(10_000, 500).expect("freshness window");
    let complete = scope_source(&operation, ScopeOutcome::Complete, 9_500, Some(9_500));

    assert_eq!(
        classify_item_absence(
            &key,
            &operation,
            ItemPresence::Absent,
            Some(&complete),
            freshness,
        ),
        AbsenceDecision::Permit,
    );
    assert_eq!(
        classify_item_absence(
            &key,
            &operation,
            ItemPresence::Present,
            Some(&complete),
            freshness,
        ),
        AbsenceDecision::Unknown(AbsenceReason::ItemPresent),
    );
    assert_eq!(
        classify_item_absence(&key, &operation, ItemPresence::Absent, None, freshness),
        AbsenceDecision::Unknown(AbsenceReason::MissingScopeObservation),
    );

    let partial = scope_source(&operation, ScopeOutcome::Partial, 9_900, Some(9_800));
    assert_eq!(
        classify_item_absence(
            &key,
            &operation,
            ItemPresence::Absent,
            Some(&partial),
            freshness,
        ),
        AbsenceDecision::Unknown(AbsenceReason::IncompleteScope(ScopeOutcome::Partial)),
    );
    let stale = scope_source(&operation, ScopeOutcome::Complete, 9_499, Some(9_499));
    assert_eq!(
        classify_item_absence(
            &key,
            &operation,
            ItemPresence::Absent,
            Some(&stale),
            freshness,
        ),
        AbsenceDecision::Unknown(AbsenceReason::StaleField),
    );
}

#[test]
fn absence_freshness_accepts_the_age_boundary_and_rejects_one_millisecond_older() {
    let key = resource("i-1234567890abcdef0");
    let operation = scope();
    let empty = tags(&key, TagCoverage::Complete);
    let deployed = deployment(&key, EstateDisposition::Deployed);
    let complete = [ScopeEvidence {
        scope: &operation,
        outcome: ScopeOutcome::Complete,
    }];
    let field = source(&key, &operation, &empty, FieldCoverage::Complete, 9_500);
    let fields = [field];
    let scope_authority = scope_source(&operation, ScopeOutcome::Complete, 9_500, Some(9_500));
    let authority = AbsenceEvidence {
        resource: &key,
        deployment: Some(&deployed),
        field_sources: &fields,
        scope_source: Some(&scope_authority),
    };
    let boundary = evaluate(input(&key, &operation, &empty, Some(&authority)), &complete);
    assert_eq!(
        status(&boundary, &key),
        Some((FindingStatus::SelectedEligible, FindingReason::None))
    );

    let stale_field = source(&key, &operation, &empty, FieldCoverage::Complete, 9_499);
    let stale_fields = [stale_field];
    let stale_field_authority = AbsenceEvidence {
        field_sources: &stale_fields,
        ..authority
    };
    let stale_field_plan = evaluate(
        input(&key, &operation, &empty, Some(&stale_field_authority)),
        &complete,
    );
    assert_eq!(
        status(&stale_field_plan, &key),
        Some((
            FindingStatus::Unknown,
            FindingReason::Deployment(AbsenceReason::StaleField)
        ))
    );

    let stale_scope = scope_source(&operation, ScopeOutcome::Complete, 9_499, Some(9_499));
    let stale_scope_authority = AbsenceEvidence {
        scope_source: Some(&stale_scope),
        ..authority
    };
    let stale_scope_plan = evaluate(
        input(&key, &operation, &empty, Some(&stale_scope_authority)),
        &complete,
    );
    assert_eq!(
        status(&stale_scope_plan, &key),
        Some((
            FindingStatus::Unknown,
            FindingReason::Deployment(AbsenceReason::StaleField)
        ))
    );
}
