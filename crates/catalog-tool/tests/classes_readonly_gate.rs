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

use catalog_tool::classes::{Class, DenyList, DenyReason, OperationFacts, classify};

const MUTATING_VERBS: &[&str] = &[
    "CreateBucket",
    "UpdateStack",
    "DeleteObject",
    "PutObject",
    "StartInstances",
    "StopInstances",
    "SendMessage",
    "InvokeFunction",
    "ExecuteStatement",
    "RunInstances",
    "GenerateDataKey",
    "TagResource",
    "UntagResource",
    "ModifyDBInstance",
    "RebootInstances",
    "TerminateInstances",
    "PublishMessage",
    "AssociateAddress",
];

fn facts(name: &str, required: bool, readonly: bool) -> OperationFacts<'_> {
    OperationFacts {
        service: "test",
        name,
        has_required_input: required,
        readonly,
    }
}

#[test]
fn mutating_verbs_are_denied_without_readonly_trait() -> Result<(), Box<dyn std::error::Error>> {
    let deny = DenyList::parse("")?;
    MUTATING_VERBS.iter().for_each(|name| {
        [false, true].iter().for_each(|required| {
            assert_eq!(
                classify(&facts(name, *required, false), &deny),
                Class::Denied(DenyReason::Mutating),
                "{name} must be denied without @readonly"
            );
        });
    });
    Ok(())
}

#[test]
fn readonly_trait_does_not_admit_a_mutating_verb() -> Result<(), Box<dyn std::error::Error>> {
    let deny = DenyList::parse("")?;
    MUTATING_VERBS.iter().for_each(|name| {
        assert_eq!(
            classify(&facts(name, false, true), &deny),
            Class::Denied(DenyReason::Mutating),
            "{name} must stay denied even with @readonly"
        );
    });
    Ok(())
}

#[test]
fn list_and_describe_without_readonly_trait_are_callable_candidates()
-> Result<(), Box<dyn std::error::Error>> {
    let deny = DenyList::parse("")?;
    assert_eq!(
        classify(&facts("ListCopyJobs", false, false), &deny),
        Class::Enumerate
    );
    assert_eq!(
        classify(&facts("DescribeExportTasks", false, false), &deny),
        Class::Enumerate
    );
    assert_eq!(
        classify(&facts("ListTagsForResource", true, false), &deny),
        Class::Expand
    );
    Ok(())
}

#[test]
fn get_without_readonly_trait_is_unclassified_not_denied() -> Result<(), Box<dyn std::error::Error>>
{
    let deny = DenyList::parse("")?;
    assert_eq!(
        classify(&facts("GetRunGroup", false, false), &deny),
        Class::Unclassified
    );
    assert_eq!(
        classify(&facts("GetIPSet", false, false), &deny),
        Class::Unclassified
    );
    Ok(())
}
