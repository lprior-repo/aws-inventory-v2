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
    let other = resource("AWS::Lambda::Function", "other-function");
    let event = |id: &str| super::super::super::change_history::ParentRef {
        kind: "AWS::Lambda::Function".to_owned(),
        id: id.to_owned(),
    };
    assert!(named.matches(ChildFamily::Lambda, &event("my-function")));
    assert!(arn.matches(ChildFamily::Lambda, &event("my-function")));
    assert!(!named.matches(ChildFamily::Lambda, &event("other-function")));
    let _ = other;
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
