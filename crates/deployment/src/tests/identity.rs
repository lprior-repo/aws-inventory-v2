use super::*;

#[test]
fn member_requires_valid_id_and_matching_organization_account_arn() -> Result<()> {
    let member = "111111111111";
    let arn = "arn:aws:organizations::000000000000:account/o-abc123def4/111111111111";
    let wrong = arn.replace(member, "222222222222");
    let bad_org = arn.replace("abc123def4", "abc123");
    let row = |id: &str, next_arn: &str| {
        map(vec![
            ("Arn", text_value(next_arn)),
            ("Id", text_value(id)),
            ("State", text_value("ACTIVE")),
        ])
    };
    let kind = "AWS::Organizations::Account";
    let (counts, selected) = run(&[
        (kind, arn, row(member, arn)),
        (kind, arn, row("222222222222", arn)),
        (kind, arn, row(member, &wrong)),
        (kind, &bad_org, row(member, &bad_org)),
        (kind, arn, row("missing", arn)),
        (kind, arn, map(vec![("State", text_value("ACTIVE"))])),
    ])?;
    assert_eq!(selected, [Some(arn)]);
    assert_eq!(counts.unclassified, 5);
    Ok(())
}

#[test]
fn scoped_role_ownership_requires_consistent_account_path_and_name() -> Result<()> {
    let arn = "arn:aws:iam::000000000000:role/service-role/team/worker";
    let role = |id: &str, path: &str, name: &str| {
        map(vec![
            ("Arn", text_value(id)),
            ("Path", text_value(path)),
            ("RoleName", text_value(name)),
        ])
    };
    let path = "/service-role/team/";
    let policy = map(vec![("$", text_value("read"))]);
    let role_kind = "AWS::IAM::Role";
    let policy_kind = "AWS::IAM::RolePolicy";
    let inline = "6:worker|4:read";
    let (counts, selected) = run_in(&[
        (ACCOUNT, "global", role_kind, arn, role(arn, path, "worker")),
        (ACCOUNT, "global", policy_kind, inline, policy.clone()),
    ])?;
    assert_eq!(selected, [Some(arn), Some(inline)]);
    assert_eq!(counts.deployed, 2);
    for (owner, record) in [
        ("111111111111", role(arn, path, "worker")),
        (ACCOUNT, role(arn, "/", "worker")),
        (ACCOUNT, role(arn, path, "other")),
        (
            ACCOUNT,
            role(&arn.replace("team", "another"), path, "worker"),
        ),
    ] {
        let (next_counts, next_selected) = run_in(&[
            (owner, "global", role_kind, arn, record),
            (owner, "global", policy_kind, inline, policy.clone()),
        ])?;
        assert!(next_selected.is_empty());
        assert_eq!(next_counts.unclassified, 2);
    }
    Ok(())
}

#[test]
fn customer_managed_policies_keep_paths_and_require_the_exact_owner() -> Result<()> {
    for partition in ["aws", "aws-cn", "aws-us-gov", "aws-iso-e", "aws-eusc"] {
        let arn = format!("arn:{partition}:iam::{ACCOUNT}:policy/team/ops/guard");
        let record = map(vec![
            ("Arn", text_value(&arn)),
            ("Path", text_value("/team/ops/")),
            ("PolicyName", text_value("guard")),
        ]);
        let kind = "AWS::IAM::ManagedPolicy";
        let (counts, selected) = run_in(&[
            (ACCOUNT, "global", kind, &arn, record.clone()),
            ("111111111111", "global", kind, &arn, record),
        ])?;
        assert_eq!(selected, [Some(arn.as_str())]);
        assert_eq!(counts.unclassified, 1);
    }
    Ok(())
}

#[test]
fn lambda_alias_partition_must_agree_with_the_region() {
    for (region, partition) in [
        ("cn-north-1", "aws-cn"),
        ("us-gov-west-1", "aws-us-gov"),
        ("us-iso-east-1", "aws-iso"),
        ("us-isob-east-1", "aws-iso-b"),
        ("eu-isoe-west-1", "aws-iso-e"),
        ("us-isof-east-1", "aws-iso-f"),
        ("eusc-de-east-1", "aws-eusc"),
    ] {
        let parent = format!("arn:{partition}:lambda:{region}:{ACCOUNT}:function:worker");
        let arn = format!("{parent}:live");
        assert_eq!(
            lambda_alias_parent(&arn, "live", ACCOUNT, region),
            Some(parent.as_str())
        );
        let incompatible = arn.replace(partition, "aws");
        assert!(lambda_alias_parent(&incompatible, "live", ACCOUNT, region).is_none());
    }
}
