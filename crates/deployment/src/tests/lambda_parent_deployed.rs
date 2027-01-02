use super::*;

fn parent_function_row<'a>(id: &'a str, name: &str) -> (&'static str, &'a str, Value) {
    (
        "AWS::Lambda::Function",
        id,
        map(vec![("FunctionName", text_value(name))]),
    )
}

fn version_row<'a>(id: &'a str, version: &str) -> (&'static str, &'a str, Value) {
    (
        "AWS::Lambda::Version",
        id,
        map(vec![
            ("FunctionName", text_value("fn-one")),
            ("Version", text_value(version)),
        ]),
    )
}

#[test]
fn version_without_parent_function_is_unclassified() -> Result<()> {
    let (counts, deployed) = run(&[version_row("fn-one:1", "1")])?;
    assert_eq!(counts.deployed, 0);
    assert_eq!(counts.unclassified, 1);
    assert_eq!(counts.excluded, 0);
    assert!(deployed.is_empty());
    Ok(())
}

#[test]
fn version_with_parent_function_is_deployed() -> Result<()> {
    let (counts, deployed) = run(&[
        version_row("fn-one:1", "1"),
        parent_function_row("fn-one", "fn-one"),
    ])?;
    assert_eq!(counts.deployed, 2);
    assert_eq!(deployed.len(), 2);
    Ok(())
}

#[test]
fn latest_version_without_parent_function_is_excluded() -> Result<()> {
    let (counts, deployed) = run(&[version_row("fn-one:$LATEST", "$LATEST")])?;
    assert_eq!(counts.excluded, 1);
    assert_eq!(counts.unclassified, 0);
    assert_eq!(counts.deployed, 0);
    assert!(deployed.is_empty());
    Ok(())
}

#[test]
fn alias_without_parent_function_is_unclassified() -> Result<()> {
    let arn = "arn:aws:lambda:us-east-1:000000000000:function:fn-one:live";
    let alias = map(vec![
        ("AliasArn", text_value(arn)),
        ("Name", text_value("live")),
    ]);
    let (counts, deployed) = run(&[("AWS::Lambda::Alias", arn, alias)])?;
    assert_eq!(counts.deployed, 0);
    assert_eq!(counts.unclassified, 1);
    assert_eq!(counts.excluded, 0);
    assert!(deployed.is_empty());
    Ok(())
}

#[test]
fn alias_with_parent_function_is_deployed() -> Result<()> {
    let arn = "arn:aws:lambda:us-east-1:000000000000:function:fn-one:live";
    let alias = map(vec![
        ("AliasArn", text_value(arn)),
        ("Name", text_value("live")),
    ]);
    let (counts, deployed) = run(&[
        ("AWS::Lambda::Alias", arn, alias),
        parent_function_row("fn-one", "fn-one"),
    ])?;
    assert_eq!(counts.deployed, 2);
    assert_eq!(deployed.len(), 2);
    Ok(())
}

#[test]
fn lambda_alias_parent_resolves_only_a_matching_alias_name() {
    let arn = "arn:aws:lambda:us-east-1:000000000000:function:fn-one:live";
    assert_eq!(
        lambda_alias_parent(arn, "live", ACCOUNT, REGION),
        Some("arn:aws:lambda:us-east-1:000000000000:function:fn-one")
    );
    assert_eq!(lambda_alias_parent(arn, "other", ACCOUNT, REGION), None);
    assert_eq!(lambda_alias_parent(arn, "live", ACCOUNT, "eu-west-1"), None);
}

#[test]
fn exclusion_reason_for_lambda_version_mentions_latest() {
    let reason = exclusion_reason("AWS::Lambda::Version").expect("version exclusion reason");
    assert!(reason.contains("$LATEST"), "{reason}");
    assert!(exclusion_reason("AWS::S3::Bucket").is_none());
}

#[test]
fn role_exclusion_reason_covers_quicksetup_and_service_roles() {
    let quick = role_exclusion_reason("AmazonSSMRoleForInstancesQuickSetup", Some("/"))
        .expect("quick setup role reason");
    assert!(quick.contains("QuickSetup"), "{quick}");
    let service = role_exclusion_reason("my-role", Some("/aws-service-role/x/"))
        .expect("aws service role reason");
    assert!(service.contains("aws-service-role"), "{service}");
    assert!(role_exclusion_reason("my-role", Some("/")).is_none());
    assert!(role_exclusion_reason("my-role", None).is_none());
}
