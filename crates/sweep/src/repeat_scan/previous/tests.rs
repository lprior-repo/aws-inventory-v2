use super::{ChildFamily, ParentIdentity, PreviousComplete};
use inventory_core::inventory::{AccountId, Region, ResourceId, ResourceKey, ScopeKey, ServiceId, OperationId, Kind};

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
    let parent = resource("function", "fn-1");
    let with_parent = scope("lambda", "ListAliases", Some(parent.clone()));
    let without_parent = scope("lambda", "ListAliases", None);
    assert!(ChildFamily::is_child_scope(&with_parent));
    assert!(!ChildFamily::is_child_scope(&without_parent));
}

#[test]
fn parent_identity_from_resource_key() {
    let key = resource("function", "my-function");
    let identity = ParentIdentity::from_resource_key(&key);
    assert_eq!(identity.kind, "function");
    assert_eq!(identity.id, "my-function");
}

#[test]
fn previous_complete_tracks_watermark() {
    let s1 = scope("lambda", "ListAliases", Some(resource("function", "fn-1")));
    let s2 = scope("lambda", "ListAliases", Some(resource("function", "fn-2")));
    let previous =
        PreviousComplete::from_rows(vec![(s1.clone(), 1000), (s2.clone(), 2000)]);
    assert_eq!(previous.watermark_ms, 2000);
    assert!(!previous.is_empty());
    assert_eq!(previous.previous_observed_at(&s1), Some(1000));
    assert_eq!(previous.previous_observed_at(&s2), Some(2000));
}

#[test]
fn previous_complete_empty_when_no_rows() {
    let previous = PreviousComplete::from_rows(vec![]);
    assert!(previous.is_empty());
    assert_eq!(previous.watermark_ms, 0);
}

#[test]
fn parent_identity_converts_to_parent_ref() {
    let key = resource("function", "my-function");
    let identity = ParentIdentity::from_resource_key(&key);
    let parent_ref = identity.as_parent_ref();
    assert_eq!(parent_ref.kind, "function");
    assert_eq!(parent_ref.id, "my-function");
}

#[test]
fn child_family_known_event_names_are_nonempty() {
    assert!(!ChildFamily::Lambda.known_event_names().is_empty());
    assert!(!ChildFamily::Sfn.known_event_names().is_empty());
    assert!(ChildFamily::Lambda
        .known_event_names()
        .contains("UpdateFunctionConfiguration"));
    assert!(ChildFamily::Sfn
        .known_event_names()
        .contains("UpdateStateMachine"));
}

#[test]
fn is_new_detects_unknown_scopes() {
    let known = scope("lambda", "ListAliases", Some(resource("function", "fn-1")));
    let unknown = scope("lambda", "ListAliases", Some(resource("function", "fn-2")));
    let previous = PreviousComplete::from_rows(vec![(known.clone(), 1000)]);
    assert!(!previous.is_new(&known));
    assert!(previous.is_new(&unknown));
}
