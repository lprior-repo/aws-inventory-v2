use catalog_tool::classes::{Class, DenyList, DenyReason, OperationFacts, classify};

const MUTATING: &[&str] = &[
    "CreateQueue",
    "DeleteBucket",
    "PutObject",
    "StartInstances",
    "TagResource",
    "Invoke",
    "Publish",
    "listQueues",
    "describeInstances",
    "getObject",
    "",
    "🚀ListThings",
];
const UNCLASSIFIED: &[&str] = &[
    "GetBucketPolicy",
    "BatchGetItem",
    "SearchResources",
    "LookupEvents",
    "SelectResourceConfig",
    "ScanUnknown",
    "QueryUnknown",
];
const MUST_DENY: &[(&str, DenyReason)] = &[
    ("GetId", DenyReason::Mutating),
    ("ReceiveMessage", DenyReason::Mutating),
    ("GetCostAndUsage", DenyReason::Paid),
    ("GetSecretValue", DenyReason::Secret),
    ("GetFunction", DenyReason::Content),
    ("GetObject", DenyReason::Content),
    ("Scan", DenyReason::Content),
    ("Query", DenyReason::Content),
    ("GetParameter", DenyReason::Secret),
    ("GetPasswordData", DenyReason::Secret),
    ("GetLogEvents", DenyReason::Content),
    ("GetMetricData", DenyReason::Paid),
    ("GetAuthorizationToken", DenyReason::Secret),
    ("GetSessionToken", DenyReason::Secret),
    ("GetRecords", DenyReason::Content),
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
fn list_describe_candidates_depend_on_required_members_not_readonly() {
    let deny = DenyList::builtin();
    ["ListQueues", "DescribeInstances", "ListObjectsV2"]
        .iter()
        .for_each(|name| {
            [false, true].iter().for_each(|readonly| {
                assert_eq!(
                    classify(&facts(name, false, *readonly), &deny),
                    Class::Enumerate
                );
                assert_eq!(
                    classify(&facts(name, true, *readonly), &deny),
                    Class::Expand
                );
            });
        });
}

#[test]
fn literal_list_describe_prefixes_allow_empty_and_lowercase_suffixes()
-> Result<(), Box<dyn std::error::Error>> {
    let deny = DenyList::parse("")?;
    [
        "List",
        "Describe",
        "Listen",
        "Listqueues",
        "Describeinstances",
    ]
    .iter()
    .try_for_each(|name| {
        if classify(&facts(name, false, false), &deny) != Class::Enumerate
            || classify(&facts(name, true, true), &deny) != Class::Expand
        {
            return Err::<(), Box<dyn std::error::Error>>(
                format!("{name} must stay a list or describe candidate").into(),
            );
        }
        Ok(())
    })?;
    Ok(())
}

#[test]
fn nonread_names_are_denied_mutating_even_when_readonly() {
    let deny = DenyList::builtin();
    MUTATING.iter().for_each(|name| {
        assert_eq!(
            classify(&facts(name, false, true), &deny),
            Class::Denied(DenyReason::Mutating)
        );
    });
}

#[test]
fn every_seed_denial_keeps_its_hand_reviewed_reason() {
    let deny = DenyList::builtin();
    assert_eq!(deny.len(), 83);
    MUST_DENY.iter().for_each(|(name, reason)| {
        assert_eq!(
            classify(&facts(name, false, true), &deny),
            Class::Denied(*reason)
        );
        assert_eq!(
            classify(&facts(name, true, false), &deny),
            Class::Denied(*reason)
        );
    });
}

#[test]
fn other_read_prefixes_stay_unclassified_even_when_input_free_and_readonly() {
    let deny = DenyList::builtin();
    UNCLASSIFIED.iter().for_each(|name| {
        assert_eq!(
            classify(&facts(name, false, true), &deny),
            Class::Unclassified
        );
        assert_eq!(
            classify(&facts(name, true, false), &deny),
            Class::Unclassified
        );
    });
}

#[test]
fn list_denial_wins_over_both_allow_rules() -> Result<(), Box<dyn std::error::Error>> {
    let deny = DenyList::parse("ListForbidden\treference-data\n")?;
    if classify(&facts("ListForbidden", false, true), &deny)
        != Class::Denied(DenyReason::ReferenceData)
        || classify(&facts("ListForbidden", true, true), &deny)
            != Class::Denied(DenyReason::ReferenceData)
    {
        return Err("list denial must win over both allow rules".into());
    }
    Ok(())
}
