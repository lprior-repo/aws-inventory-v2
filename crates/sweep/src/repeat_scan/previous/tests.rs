use super::{ChildFamily, ParentIdentity, PreviousComplete};
use inventory_core::inventory::{
    AccountId, Kind, OperationId, Region, ResourceId, ResourceKey, ScopeKey, ServiceId,
};
use inventory_engine::inventory::{CompletedSweep, SweepId};

fn scope(service: &str, operation: &str, parent: Option<ResourceKey>) -> ScopeKey {
    ScopeKey::new(
        AccountId::parse("123456789012").unwrap(),
        Region::parse("us-east-1").unwrap(),
        ServiceId::parse(service).unwrap(),
        OperationId::parse(operation).unwrap(),
        parent,
    )
    .unwrap()
}

fn resource(kind: &str, id: &str) -> ResourceKey {
    ResourceKey {
        account: AccountId::parse("123456789012").unwrap(),
        region: Region::parse("us-east-1").unwrap(),
        kind: Kind::parse(kind).unwrap(),
        id: ResourceId::parse(id).unwrap(),
    }
}

fn previous(scopes: Vec<(ScopeKey, i64)>) -> PreviousComplete {
    PreviousComplete::from_snapshot(CompletedSweep {
        sweep_id: SweepId::new("previous-complete".to_owned()).unwrap(),
        started_at_ms: 1_000,
        authority_fingerprint: [7; 32],
        observations: scopes,
    })
}

fn previous_incomplete(scopes: Vec<(ScopeKey, i64)>) -> PreviousComplete {
    PreviousComplete {
        sweep_id: SweepId::new("previous-incomplete".to_owned()).unwrap(),
        watermark_ms: 1_000,
        authority_fingerprint: [7; 32],
        observations: scopes.into_iter().collect(),
        complete: false,
    }
}

#[test]
fn lambda_child_operations_are_recognized() {
    for op in [
        "ListAliases",
        "ListVersionsByFunction",
        "ListFunctionUrlConfigs",
        "ListFunctionEventInvokeConfigs",
        "ListProvisionedConcurrencyConfigs",
        "GetFunctionConfiguration",
    ] {
        assert_eq!(
            ChildFamily::for_scope("lambda", op),
            Some(ChildFamily::Lambda),
            "{op}"
        );
    }
}

#[test]
fn sfn_child_operations_are_recognized() {
    for op in [
        "ListStateMachineVersions",
        "ListStateMachineAliases",
        "DescribeStateMachineAlias",
    ] {
        assert_eq!(
            ChildFamily::for_scope("sfn", op),
            Some(ChildFamily::Sfn),
            "{op}"
        );
    }
}

#[test]
fn non_child_operations_are_not_recognized() {
    assert_eq!(ChildFamily::for_scope("lambda", "ListFunctions"), None);
    assert_eq!(ChildFamily::for_scope("sfn", "ListStateMachines"), None);
    assert_eq!(ChildFamily::for_scope("ec2", "DescribeInstances"), None);
}

#[test]
fn child_scope_requires_parent() {
    let parent = resource("AWS::Lambda::Function", "fn-1");
    let with_parent = scope("lambda", "ListAliases", Some(parent.clone()));
    let without_parent = scope("lambda", "ListAliases", None);
    assert!(ChildFamily::is_child_scope(&with_parent));
    assert!(!ChildFamily::is_child_scope(&without_parent));
}

#[test]
fn parent_identity_uses_canonical_kind() {
    let key = resource("AWS::Lambda::Function", "my-function");
    let identity = ParentIdentity::from_resource_key(&key);
    assert_eq!(identity.kind, "AWS::Lambda::Function");
    assert_eq!(identity.id, "my-function");
    assert_eq!(identity.as_parent_ref().kind, "AWS::Lambda::Function");
}

#[test]
fn parent_identity_matches_name_and_arn() {
    let named = ParentIdentity::from_resource_key(&resource(
        "AWS::Lambda::Function",
        "my-function",
    ));
    let arn = ParentIdentity::from_resource_key(&resource(
        "AWS::Lambda::Function",
        "arn:aws:lambda:us-east-1:123456789012:function:my-function",
    ));
    let event = |id: &str| super::super::super::change_history::ParentRef {
        kind: "AWS::Lambda::Function".to_owned(),
        id: id.to_owned(),
    };
    assert!(named.matches(ChildFamily::Lambda, &event("my-function")));
    assert!(arn.matches(ChildFamily::Lambda, &event("my-function")));
    assert!(!named.matches(ChildFamily::Lambda, &event("other-function")));
}

#[test]
fn previous_complete_tracks_watermark_and_fingerprint() {
    let s1 = scope("lambda", "ListAliases", Some(resource("AWS::Lambda::Function", "fn-1")));
    let s2 = scope("lambda", "ListAliases", Some(resource("AWS::Lambda::Function", "fn-2")));
    let previous = previous(vec![(s1.clone(), 1000), (s2.clone(), 2000)]);
    assert_eq!(previous.watermark_ms, 1000);
    assert!(previous.compatible(Some([7; 32])));
    assert!(!previous.compatible(Some([8; 32])));
    assert_eq!(previous.previous_observed_at(&s1), Some(1000));
    assert_eq!(previous.previous_observed_at(&s2), Some(2000));
}

#[test]
fn previous_complete_without_observations_is_not_compatible() {
    let previous = previous(vec![]);
    assert!(!previous.compatible(Some([7; 32])));
}

#[test]
fn child_family_known_event_names_include_configuration_changes() {
    assert!(ChildFamily::Lambda
        .known_event_names()
        .contains("UpdateFunctionConfiguration"));
    assert!(ChildFamily::Sfn
        .known_event_names()
        .contains("UpdateStateMachine"));
}

#[test]
fn canonical_parent_normalises_bare_and_arn_forms() {
    let bare = super::canonical_parent(super::CanonicalParentSource {
        kind: "AWS::Lambda::Function",
        id: "fn-1",
        account: Some("123456789012"),
        region: Some("us-east-1"),
    });
    let arn = super::canonical_parent(super::CanonicalParentSource {
        kind: "AWS::Lambda::Function",
        id: "arn:aws:lambda:us-east-1:123456789012:function:fn-1",
        account: None,
        region: None,
    });
    let qualified = super::canonical_parent(super::CanonicalParentSource {
        kind: "AWS::Lambda::Function",
        id: "arn:aws:lambda:us-east-1:123456789012:function:fn-1:prod",
        account: None,
        region: None,
    });
    assert_eq!(bare, arn);
    assert_eq!(bare.unwrap().name, "fn-1");
    assert_eq!(qualified.unwrap().name, "fn-1");
    assert!(super::canonical_parent(super::CanonicalParentSource {
        kind: "AWS::Lambda::Function",
        id: "",
        account: None,
        region: None,
    }).is_none());
}

#[test]
fn bare_name_event_matches_parent_identity() {
    let identity = super::ParentIdentity::from_resource_key(&resource("AWS::Lambda::Function", "fn-1"));
    let event = |id: &str| super::super::super::change_history::ParentRef { kind: "AWS::Lambda::Function".to_owned(), id: id.to_owned() };
    assert!(identity.matches(super::ChildFamily::Lambda, &event("fn-1")));
    assert!(!identity.matches(super::ChildFamily::Lambda, &event("fn-2")));
}

#[test]
fn parent_identity_matches_qualified_arn_to_bare_name() {
    let bare = super::ParentIdentity::from_resource_key(&resource("AWS::Lambda::Function", "fn-1"));
    let event = |id: &str| super::super::super::change_history::ParentRef {
        kind: "AWS::Lambda::Function".to_owned(),
        id: id.to_owned(),
    };
    assert!(bare.matches(super::ChildFamily::Lambda, &event("arn:aws:lambda:us-east-1:123456789012:function:fn-1:prod")));
    assert!(bare.matches(super::ChildFamily::Lambda, &event("arn:aws:lambda:us-east-1:123456789012:function:fn-1")));
    assert!(!bare.matches(super::ChildFamily::Lambda, &event("arn:aws:lambda:us-east-1:123456789012:function:fn-2")));
}

#[test]
fn window_since_uses_watermark_not_min_observed() {
    let s1 = scope("lambda", "ListAliases", Some(resource("AWS::Lambda::Function", "fn-1")));
    let s2 = scope("lambda", "ListAliases", Some(resource("AWS::Lambda::Function", "fn-2")));
    let previous = previous(vec![(s1.clone(), 2000), (s2.clone(), 2000)]);
    assert_eq!(previous.watermark_ms, 1000);
    assert_eq!(previous.window_since_ms(), 1000);
    assert_eq!(previous.min_observed_at(), 2000);
}

#[test]
fn history_covers_child_changes_except_provisioned_concurrency() {
    assert!(ChildFamily::history_covers_child_changes("lambda", "ListAliases"));
    assert!(ChildFamily::history_covers_child_changes("lambda", "ListVersionsByFunction"));
    assert!(ChildFamily::history_covers_child_changes("sfn", "ListStateMachineVersions"));
    assert!(!ChildFamily::history_covers_child_changes("lambda", "ListProvisionedConcurrencyConfigs"));
}

#[test]
fn min_observed_at_uses_earliest_scope_not_latest() {
    let s1 = scope("lambda", "ListAliases", Some(resource("AWS::Lambda::Function", "fn-1")));
    let s2 = scope("lambda", "ListAliases", Some(resource("AWS::Lambda::Function", "fn-2")));
    let previous = previous(vec![(s1.clone(), 2000), (s2.clone(), 1000)]);
    assert_eq!(previous.min_observed_at(), 1000);
    assert_eq!(previous.window_since_ms(), 1000);
}

#[test]
fn is_fresh_within_age_limit() {
    let s1 = scope("lambda", "ListAliases", Some(resource("AWS::Lambda::Function", "fn-1")));
    let prev = previous(vec![(s1, 1_000)]);
    assert!(prev.is_fresh(1_000 + super::MAX_AGE_MS));
    assert!(!prev.is_fresh(1_000 + super::MAX_AGE_MS + 1));
    assert!(!prev.is_fresh(999));
}

#[test]
fn incomplete_previous_is_not_complete() {
    let s1 = scope("lambda", "ListAliases", Some(resource("AWS::Lambda::Function", "fn-1")));
    let prev = previous_incomplete(vec![(s1, 1_000)]);
    assert!(!prev.is_complete());
    let prev = previous(vec![(scope("lambda", "ListAliases", Some(resource("AWS::Lambda::Function", "fn-1"))), 1_000)]);
    assert!(prev.is_complete());
}

#[test]
fn an_old_observation_is_not_reused_even_when_the_previous_sweep_is_recent() {
    let old = scope("lambda", "ListAliases", Some(resource("AWS::Lambda::Function", "fn-old")));
    let recent = scope("lambda", "ListAliases", Some(resource("AWS::Lambda::Function", "fn-recent")));
    let now = 1_000 + super::MAX_AGE_MS + 1;
    let prev = previous(vec![(old.clone(), 1_000), (recent.clone(), 1_001)]);
    assert_eq!(prev.reusable_observed_at(&old, now), None);
    assert_eq!(prev.reusable_observed_at(&recent, now), Some(1_001));
    assert_eq!(prev.reusable_observed_at(&recent, 1_000), None);
}

#[test]
fn is_new_detects_unknown_scopes() {
    let known = scope(
        "lambda",
        "ListAliases",
        Some(resource("AWS::Lambda::Function", "fn-1")),
    );
    let unknown = scope(
        "lambda",
        "ListAliases",
        Some(resource("AWS::Lambda::Function", "fn-2")),
    );
    let previous = previous(vec![(known.clone(), 1000)]);
    assert!(!previous.is_new(&known));
    assert!(previous.is_new(&unknown));
}

#[test]
fn late_event_after_scan2_carry_still_uses_scan1_observed_time_minus_overlap() {
    use crate::change_history::{
        ChangeEvent, ChangeWindow, EventName, HistoryOutcome, ParentRef, evaluate_history,
    };
    let s1 = scope("lambda", "ListAliases", Some(resource("AWS::Lambda::Function", "fn-1")));
    let previous = previous(vec![(s1.clone(), 1_000)]);
    let window = ChangeWindow { since_ms: previous.window_since_ms(), until_ms: 2_000_000, overlap_ms: 900_000 };
    let parent = ParentRef { kind: "AWS::Lambda::Function".to_owned(), id: "fn-1".to_owned() };
    let in_window = ChangeEvent { name: EventName("CreateFunction".to_owned()), parent: parent.clone(), occurred_at_ms: 1_000 - 900_000 + 1, failed: false };
    let outcome = evaluate_history(window, vec![in_window], &ChildFamily::Lambda.known_event_names());
    let HistoryOutcome::Complete(changed) = outcome else { panic!("in-window event must be Complete") };
    assert!(changed.contains(&parent));
    let out_window = ChangeEvent { name: EventName("CreateFunction".to_owned()), parent: parent.clone(), occurred_at_ms: 1_000 - 900_000 - 1, failed: false };
    let outcome = evaluate_history(window, vec![out_window], &ChildFamily::Lambda.known_event_names());
    let HistoryOutcome::Complete(changed) = outcome else { panic!("out-of-window event must be Complete") };
    assert!(!changed.contains(&parent));
    assert!(changed.is_empty());
}

#[test]
fn get_policy_is_a_lambda_child_scope() {
    assert_eq!(super::ChildFamily::for_scope("lambda", "GetPolicy"), Some(super::ChildFamily::Lambda));
    assert_eq!(super::ChildFamily::for_scope("lambda", "GetFunction"), None);
    assert_eq!(super::ChildFamily::for_scope("lambda", "ListFunctions"), None);
}

#[test]
fn lambda_known_event_names_include_permission_events() {
    let known = super::ChildFamily::Lambda.known_event_names();
    assert!(known.contains("AddPermission"));
    assert!(known.contains("RemovePermission"));
    assert!(!known.contains("GetPolicy"));
}

#[test]
fn bare_name_with_alias_or_version_matches_parent() {
    let identity = super::ParentIdentity::from_resource_key(&resource("AWS::Lambda::Function", "fn-1"));
    let event = |id: &str| super::super::super::change_history::ParentRef { kind: "AWS::Lambda::Function".to_owned(), id: id.to_owned() };
    assert!(identity.matches(super::ChildFamily::Lambda, &event("fn-1:prod")));
    assert!(identity.matches(super::ChildFamily::Lambda, &event("fn-1:1")));
    assert!(!identity.matches(super::ChildFamily::Lambda, &event("fn-2:prod")));
}

#[test]
fn stored_arn_parent_matches_bare_event_name() {
    let identity = super::ParentIdentity::from_resource_key(&resource("AWS::Lambda::Function", "arn:aws:lambda:us-east-1:123456789012:function:fn-1"));
    let event = |id: &str| super::super::super::change_history::ParentRef { kind: "AWS::Lambda::Function".to_owned(), id: id.to_owned() };
    assert!(identity.matches(super::ChildFamily::Lambda, &event("fn-1")));
    assert!(identity.matches(super::ChildFamily::Lambda, &event("fn-1:prod")));
}

#[test]
fn window_since_uses_started_at_ms_not_ended_at_ms() {
    let s1 = scope("lambda", "ListAliases", Some(resource("AWS::Lambda::Function", "fn-1")));
    let previous = previous(vec![(s1.clone(), 2_000)]);
    assert_eq!(previous.watermark_ms, 1_000);
    assert_eq!(previous.window_since_ms(), 1_000);
    let window = crate::change_history::ChangeWindow { since_ms: previous.window_since_ms(), until_ms: 2_000_000, overlap_ms: 900_000 };
    let parent = crate::change_history::ParentRef { kind: "AWS::Lambda::Function".to_owned(), id: "fn-1".to_owned() };
    let event = crate::change_history::ChangeEvent { name: crate::change_history::EventName("CreateFunction".to_owned()), parent: parent.clone(), occurred_at_ms: 1_001, failed: false };
    let outcome = crate::change_history::evaluate_history(window, vec![event], &super::ChildFamily::Lambda.known_event_names());
    let crate::change_history::HistoryOutcome::Complete(changed) = outcome else { panic!("event at started_at_ms + 1 must be Complete") };
    assert!(changed.contains(&parent));
}

#[test]
fn sfn_bare_id_keeps_colon() {
    let bare = super::canonical_parent(super::CanonicalParentSource {
        kind: "AWS::StepFunctions::StateMachine",
        id: "sm-1:2",
        account: Some("123456789012"),
        region: Some("us-east-1"),
    });
    assert_eq!(bare.unwrap().name, "sm-1:2");
    let lambda = super::canonical_parent(super::CanonicalParentSource {
        kind: "AWS::Lambda::Function",
        id: "fn-1:prod",
        account: Some("123456789012"),
        region: Some("us-east-1"),
    });
    assert_eq!(lambda.unwrap().name, "fn-1");
}

#[test]
fn stored_bare_parent_matches_arn_function_name_event() {
    let identity = super::ParentIdentity::from_resource_key(&resource("AWS::Lambda::Function", "fn-1"));
    let event = |id: &str| super::super::super::change_history::ParentRef { kind: "AWS::Lambda::Function".to_owned(), id: id.to_owned() };
    assert!(identity.matches(super::ChildFamily::Lambda, &event("arn:aws:lambda:us-east-1:123456789012:function:fn-1")));
    assert!(!identity.matches(super::ChildFamily::Lambda, &event("arn:aws:lambda:us-east-1:123456789012:function:fn-2")));
}
