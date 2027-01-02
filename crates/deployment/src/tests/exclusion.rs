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
