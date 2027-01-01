use super::{
    EvidenceSource, LinkedFlag, Scope, VpcEvidenceState, VpcSources, aws_role, components,
    observe_linked,
};
use std::collections::HashMap;

fn source(account: &str, region: &str, kind: &str, id: &str) -> EvidenceSource {
    EvidenceSource {
        account: account.to_owned(),
        region: region.to_owned(),
        kind: kind.to_owned(),
        id: id.to_owned(),
    }
}

#[test]
fn vpc_state_precedence() {
    use VpcEvidenceState::{Ambiguous, Default, Incomplete, Missing, OwnerCreated};
    let vpc = source("a", "r", "AWS::EC2::VPC", "vpc-1");
    let mut scope = Scope::default();
    assert_eq!(scope.vpc_state("vpc-1"), Missing);
    for (default, owner, incomplete, ambiguous, state) in [
        (false, false, false, false, Missing),
        (true, false, false, false, Default),
        (false, true, false, false, OwnerCreated),
        (false, false, true, false, Incomplete),
        (true, false, true, false, Incomplete),
        (false, true, true, false, Incomplete),
        (true, true, false, false, Ambiguous),
        (true, true, true, false, Ambiguous),
        (false, false, false, true, Ambiguous),
        (false, true, true, true, Ambiguous),
    ] {
        let sources = VpcSources {
            default: default.then_some(vpc.clone()),
            owner_created: owner.then_some(vpc.clone()),
            incomplete: incomplete.then_some(vpc.clone()),
            ambiguous: ambiguous.then_some(vpc.clone()),
        };
        scope.vpc_sources.insert("vpc-1".to_owned(), sources);
        assert_eq!(scope.vpc_state("vpc-1"), state);
        assert_eq!(scope.vpc_state("vpc-2"), Missing);
    }
}

#[test]
fn observe_linked_prefers_true_even_over_an_earlier_false() {
    let early = source("a", "r", "K", "1");
    let late = source("b", "r", "K", "2");
    let mut values = HashMap::new();
    observe_linked(&mut values, "k", false, early.clone());
    assert_eq!(
        values.get("k"),
        Some(&LinkedFlag {
            value: false,
            source: early.clone()
        })
    );
    observe_linked(&mut values, "k", true, late.clone());
    let winner = LinkedFlag {
        value: true,
        source: late,
    };
    assert_eq!(values.get("k"), Some(&winner));
    observe_linked(&mut values, "k", false, early);
    assert_eq!(values, HashMap::from([("k".to_owned(), winner)]));
}

#[test]
fn linked_ties_use_account_region_kind_then_id_in_either_order() {
    let first = source("a", "b", "C", "2");
    for later in [
        source("b", "a", "A", "1"),
        source("a", "c", "A", "1"),
        source("a", "b", "D", "1"),
        source("a", "b", "C", "3"),
    ] {
        for value in [false, true] {
            let mut values = HashMap::new();
            observe_linked(&mut values, "forward", value, first.clone());
            observe_linked(&mut values, "reverse", value, later.clone());
            observe_linked(&mut values, "forward", value, later.clone());
            observe_linked(&mut values, "reverse", value, first.clone());
            let winner = LinkedFlag {
                value,
                source: first.clone(),
            };
            assert_eq!(
                values,
                HashMap::from([
                    ("forward".to_owned(), winner.clone()),
                    ("reverse".to_owned(), winner)
                ])
            );
        }
    }
}

#[test]
fn components_require_exact_byte_lengths_separator_and_end() {
    assert_eq!(components("5:arole|6:policy"), Some(("arole", "policy")));
    assert_eq!(components("3:a|b|3:c:d"), Some(("a|b", "c:d")));
    assert_eq!(components("2:é|1:p"), Some(("é", "p")));
    for invalid in [
        "1:arole:1:policy",
        "5:arole|6:policy:extra",
        "0:|1:p",
        "1:r|0:",
        "2:arole|6:policy",
        "5:arole|6:policy|",
        "5:arole",
        "1:r:1:p",
        "01:r|1:p",
        "1:r|01:p",
        "1:é|1:p",
        "1:r|2:p",
        "1:r|1:é",
    ] {
        assert_eq!(components(invalid), None, "{invalid}");
    }
}

#[test]
fn aws_role_checks_reserved_path_prefixes_or_exact_quick_setup_names() {
    for (name, path, result) in [
        ("ServiceRole", "/aws-service-role/", true),
        ("Admin", "/aws-reserved/team/", true),
        ("AmazonSSMRoleForInstancesQuickSetup", "/", true),
        ("AmazonSSMRoleForAutomationAssumeQuickSetup", "/", true),
        ("AmazonSSMRoleForInstancesQuickSetupX", "/", false),
        ("ServiceRole", "/aws-service-role", false),
        ("Admin", "/team/aws-reserved/", false),
    ] {
        assert_eq!(aws_role(name, path), result, "{name} {path}");
    }
}
