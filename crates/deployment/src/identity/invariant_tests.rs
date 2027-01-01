use super::{iam_identity, organization_partition, regional_partition};

const ACCOUNT: &str = "123456789012";
const ROLE: &str = "AWS::IAM::Role";

#[test]
fn regional_partition_validates_syntax_not_region_membership() {
    for (region, partition) in [
        ("us-east-1", "aws"),
        ("us-unknown-1", "aws"),
        ("cnx-east-1", "aws"),
        ("cn-north-1", "aws-cn"),
        ("us-gov-west-1", "aws-us-gov"),
        ("us-iso-east-1", "aws-iso"),
        ("us-isob-east-1", "aws-iso-b"),
        ("eu-isoe-west-1", "aws-iso-e"),
        ("us-isof-east-1", "aws-iso-f"),
        ("eusc-de-1", "aws-eusc"),
    ] {
        assert_eq!(regional_partition(region), Some(partition), "{region}");
    }
    for invalid in [
        "",
        "us-east-1 ",
        "US-EAST-1",
        "cn-east-",
        "us-gov-1a",
        "us-east--1",
    ] {
        assert_eq!(regional_partition(invalid), None, "{invalid}");
    }
    assert_eq!(
        regional_partition(&format!("{}-1", "r".repeat(62))),
        Some("aws")
    );
    assert_eq!(regional_partition(&format!("{}-1", "r".repeat(63))), None);
}

#[test]
fn organization_partition_checks_org_and_both_accounts() {
    let member = "210987654321";
    for (size, partition, result) in [
        (9, "aws", None),
        (10, "aws", Some("aws")),
        (32, "aws-cn", Some("aws-cn")),
        (33, "aws", None),
    ] {
        let org = "a".repeat(size);
        let arn = format!("arn:{partition}:organizations::{ACCOUNT}:account/o-{org}/{member}");
        assert_eq!(organization_partition(&arn, member), result, "{arn}");
    }
    for (owner, org, id, requested) in [
        (ACCOUNT, "ABCDEFGHIJ", member, member),
        (ACCOUNT, "abcde-fghi", member, member),
        (ACCOUNT, "abcdefghij", ACCOUNT, member),
        ("123", "abcdefghij", member, member),
        (ACCOUNT, "abcdefghij", "123", "123"),
    ] {
        let arn = format!("arn:aws:organizations::{owner}:account/o-{org}/{id}");
        assert_eq!(organization_partition(&arn, requested), None, "{arn}");
    }
}

#[test]
fn iam_root_names_have_kind_specific_fields_and_limits() {
    for (kind, prefix, field, limit) in [
        (ROLE, "role", "RoleName", 64),
        ("AWS::IAM::User", "user", "UserName", 64),
        ("AWS::IAM::ManagedPolicy", "policy", "PolicyName", 128),
        (
            "AWS::IAM::InstanceProfile",
            "instance-profile",
            "InstanceProfileName",
            128,
        ),
    ] {
        let name = "p".repeat(limit);
        let arn = format!("arn:aws-cn:iam::{ACCOUNT}:{prefix}/{name}");
        let parsed = iam_identity(&arn, kind, ACCOUNT)
            .map(|item| (item.partition, item.path, item.name, item.name_field));
        assert_eq!(
            parsed,
            Some(("aws-cn", "/", name.as_str(), field)),
            "{kind}"
        );
        assert!(
            iam_identity(&format!("{arn}x"), kind, ACCOUNT).is_none(),
            "{kind}"
        );
    }
}

#[test]
fn iam_path_includes_both_slashes_but_not_name() {
    let longest = format!("/{}/", "p".repeat(510));
    for (path, name) in [
        ("/", "Admin"),
        ("/team/admin/", "Admin"),
        (longest.as_str(), "A_+=,.@-"),
    ] {
        let arn = format!("arn:aws:iam::{ACCOUNT}:role{path}{name}");
        let parsed = iam_identity(&arn, ROLE, ACCOUNT)
            .map(|item| (item.partition, item.path, item.name, item.name_field));
        assert_eq!(parsed, Some(("aws", path, name, "RoleName")));
    }
    let oversized = format!("arn:aws:iam::{ACCOUNT}:role/{}/Name", "p".repeat(511));
    assert!(iam_identity(&oversized, ROLE, ACCOUNT).is_none());
}

#[test]
fn iam_rejects_invalid_resources_owners_and_global_headers() {
    for (resource, kind, owner, account) in [
        ("role/Bad Name", ROLE, ACCOUNT, ACCOUNT),
        ("role/Bad Path/Admin", ROLE, ACCOUNT, ACCOUNT),
        ("role/", ROLE, ACCOUNT, ACCOUNT),
        ("roleAdmin", ROLE, ACCOUNT, ACCOUNT),
        ("role/Admin", ROLE, ACCOUNT, "210987654321"),
        ("role/Admin", ROLE, "123", "123"),
        ("user/Admin", ROLE, ACCOUNT, ACCOUNT),
        ("role/Admin", "AWS::IAM::Group", ACCOUNT, ACCOUNT),
    ] {
        let arn = format!("arn:aws:iam::{owner}:{resource}");
        assert!(iam_identity(&arn, kind, account).is_none(), "{arn} {kind}");
    }
    for header in [
        "arn:aws:iam:us-east-1",
        "arn:other:iam:",
        "arn:aws:sts:",
        "aws:iam:",
    ] {
        let arn = format!("{header}:{ACCOUNT}:role/Admin");
        assert!(iam_identity(&arn, ROLE, ACCOUNT).is_none(), "{arn}");
    }
}
