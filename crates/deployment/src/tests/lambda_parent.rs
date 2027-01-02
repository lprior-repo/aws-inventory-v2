use super::*;

fn function_row<'a>(id: &'a str, name: &str) -> (&'static str, &'a str, Value) {
    (
        "AWS::Lambda::Function",
        id,
        map(vec![("FunctionName", text_value(name))]),
    )
}

#[test]
fn lambda_version_requires_a_live_parent_function_row() -> Result<()> {
    let version = map(vec![
        ("FunctionName", text_value("fn-one")),
        ("Version", text_value("1")),
    ]);
    let (counts, deployed) = run(&[
        ("AWS::Lambda::Version", "fn-one:1", version.clone()),
        function_row("fn-one", "fn-one"),
    ])?;
    assert_eq!(counts.deployed, 2);
    assert_eq!(deployed.len(), 2);

    let (counts, deployed) = run(&[("AWS::Lambda::Version", "fn-one:1", version)])?;
    assert_eq!(counts.deployed, 0);
    assert_eq!(counts.unclassified, 1);
    assert!(deployed.is_empty());
    Ok(())
}

#[test]
fn latest_version_is_excluded_without_a_parent_function_row() -> Result<()> {
    let latest = map(vec![
        ("FunctionName", text_value("fn-one")),
        ("Version", text_value("$LATEST")),
    ]);
    let (counts, deployed) = run(&[("AWS::Lambda::Version", "fn-one:$LATEST", latest)])?;
    assert_eq!(counts.excluded, 1);
    assert_eq!(counts.unclassified, 0);
    assert!(deployed.is_empty());
    Ok(())
}

#[test]
fn lambda_alias_requires_a_live_parent_function_row() -> Result<()> {
    let arn = "arn:aws:lambda:us-east-1:000000000000:function:fn-one:live";
    let alias = map(vec![
        ("AliasArn", text_value(arn)),
        ("Name", text_value("live")),
    ]);
    let (counts, deployed) = run(&[
        ("AWS::Lambda::Alias", arn, alias.clone()),
        function_row("fn-one", "fn-one"),
    ])?;
    assert_eq!(counts.deployed, 2);
    assert_eq!(deployed.len(), 2);

    let (counts, deployed) = run(&[("AWS::Lambda::Alias", arn, alias)])?;
    assert_eq!(counts.deployed, 0);
    assert_eq!(counts.unclassified, 1);
    assert!(deployed.is_empty());
    Ok(())
}

#[test]
fn published_version_accepts_its_real_qualified_arn() -> Result<()> {
    let arn = format!("arn:aws:lambda:{REGION}:{ACCOUNT}:function:fn-one:3");
    let version = map(vec![
        ("FunctionName", text_value("fn-one")),
        ("FunctionArn", text_value(&arn)),
        ("Version", text_value("3")),
    ]);
    let (counts, deployed) = run(&[
        ("AWS::Lambda::Version", &arn, version),
        function_row(
            &format!("arn:aws:lambda:{REGION}:{ACCOUNT}:function:fn-one"),
            "fn-one",
        ),
    ])?;
    assert_eq!(counts.deployed, 2);
    assert_eq!(deployed.len(), 2);
    Ok(())
}

#[test]
fn exclusion_reasons_cover_conditional_and_aws_managed_kinds() {
    let latest = exclusion_reason("AWS::Lambda::Version").expect("version exclusion reason");
    assert!(latest.contains("$LATEST"), "{latest}");
    assert!(exclusion_reason("AWS::S3::Bucket").is_none());
    assert!(exclusion_reason("AWS::Fictional::Resource").is_none());

    let quick = role_exclusion_reason("AmazonSSMRoleForInstancesQuickSetup", Some("/"))
        .expect("quick setup role reason");
    assert!(quick.contains("QuickSetup"), "{quick}");
    let service = role_exclusion_reason("svc-role", Some("/aws-service-role/events.amazonaws.com/"))
        .expect("aws service role reason");
    assert!(service.contains("aws-service-role"), "{service}");
    let reserved = role_exclusion_reason("AWSSSO_ABC_DO_NOT_DELETE", Some("/aws-reserved/sso/"))
        .expect("aws reserved role reason");
    assert!(reserved.contains("aws-reserved"), "{reserved}");
    assert!(role_exclusion_reason("my-role", Some("/")).is_none());
    assert!(role_exclusion_reason("my-role", None).is_none());
}
