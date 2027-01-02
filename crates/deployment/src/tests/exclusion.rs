use super::*;

fn role(name: &str, path: &str) -> Result<Record> {
    Ok(Record::encode(&map(vec![
        ("RoleName", text_value(name)),
        ("Path", text_value(path)),
    ]))?)
}

#[test]
fn a_service_role_is_explained_by_its_path_and_a_customer_role_has_no_reason() -> Result<()> {
    let catalog = Catalog::open(include_bytes!("../../../../catalog/aws-api.catalog"))?;
    for (name, path, expected) in [
        (
            "svc",
            "/aws-service-role/events.amazonaws.com/",
            Some("aws-service-role"),
        ),
        (
            "sso",
            "/aws-reserved/sso.amazonaws.com/",
            Some("aws-reserved"),
        ),
        (
            "AmazonSSMRoleForInstancesQuickSetup",
            "/",
            Some("QuickSetup"),
        ),
        ("mine", "/", None),
    ] {
        let record = role(name, path)?;
        let reason =
            record_exclusion_reason(&stored("AWS::IAM::Role", record.as_bytes()), catalog)?;
        match expected {
            Some(text) => assert!(reason.is_some_and(|reason| reason.contains(text)), "{name}"),
            None => assert_eq!(reason, None, "{name}"),
        }
    }
    Ok(())
}

#[test]
fn kinds_that_are_never_excluded_have_no_reason() {
    for kind in [
        "AWS::S3::Bucket",
        "AWS::Lambda::Version",
        "AWS::Lambda::Alias",
        "AWS::Fictional::Resource",
    ] {
        assert_eq!(exclusion_reason(kind), None, "{kind}");
    }
}

#[test]
fn latest_lambda_version_has_record_specific_report_reason() -> Result<()> {
    let catalog = Catalog::open(include_bytes!("../../../../catalog/aws-api.catalog"))?;
    let latest = Stored {
        id: "arn:aws:lambda:us-east-1:000000000000:function:example:$LATEST",
        ..stored("AWS::Lambda::Version", &[])
    };
    assert_eq!(
        Evidence::default().lambda_parent(latest),
        Some(Deployment::Excluded)
    );
    assert_eq!(
        record_exclusion_reason(&latest, catalog)?,
        Some("$LATEST Lambda version: mutable head, not a published version")
    );
    let published = Stored {
        id: "arn:aws:lambda:us-east-1:000000000000:function:example:1",
        ..latest
    };
    assert_eq!(record_exclusion_reason(&published, catalog)?, None);
    let alias = Stored {
        kind: "AWS::Lambda::Alias",
        ..latest
    };
    assert_eq!(record_exclusion_reason(&alias, catalog)?, None);
    assert_eq!(exclusion_reason("AWS::Lambda::Version"), None);
    Ok(())
}

#[test]
fn lambda_version_latest_is_excluded_but_published_version_with_live_function_is_deployed() -> Result<()> {
    let parent = "arn:aws:lambda:us-east-1:000000000000:function:checkout";
    let latest = format!("{parent}:$LATEST");
    let published = format!("{parent}:1");
    let function = |id: &str| map(vec![("FunctionArn", text_value(id))]);
    let (counts, deployed) = run(&[
        ("AWS::Lambda::Function", parent, function(parent)),
        ("AWS::Lambda::Version", &latest, map(vec![("Version", text_value("$LATEST"))])),
        ("AWS::Lambda::Version", &published, map(vec![("Version", text_value("1"))])),
    ])?;
    assert_eq!(deployed, vec![Some(parent), Some(published.as_str())]);
    assert_eq!(counts.excluded, 1);
    assert_eq!(counts.unclassified, 0);
    Ok(())
}

#[test]
fn quick_setup_role_name_alone_excludes_a_root_path_role() -> Result<()> {
    let catalog = Catalog::open(include_bytes!("../../../../catalog/aws-api.catalog"))?;
    let record = role("AmazonSSMRoleForInstancesQuickSetup", "/")?;
    let reason = record_exclusion_reason(&stored("AWS::IAM::Role", record.as_bytes()), catalog)?;
    assert!(reason.is_some_and(|r| r.contains("QuickSetup")));
    let record = role("mine", "/")?;
    assert_eq!(record_exclusion_reason(&stored("AWS::IAM::Role", record.as_bytes()), catalog)?, None);
    Ok(())
}
