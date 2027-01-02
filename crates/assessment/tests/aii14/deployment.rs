use super::*;

#[tokio::test]
async fn every_iac_source_requires_authoritative_deployment_scope() -> Result<(), Box<dyn Error>> {
    let fixture = scalar_fixture(Some(RESOURCE_ID), true)?;
    let index = EdgeIndex::build(&[])?;
    let value = scalar_fixture_value(fixture.scalar, true)?;

    let mut cfn_properties = Map::new();
    cfn_properties.extend(nested(&fixture.property, value.clone()));
    let cfn = json!({"Resources":{"Bucket":{
        "Type":"AWS::EC2::Instance","PhysicalResourceId":"other-id","Properties":cfn_properties,
    }}})
    .to_string();

    let mut cdk_properties = Map::new();
    cdk_properties.extend(nested(&fixture.property, value.clone()));
    let cdk_template = json!({"Resources":{"Bucket":{
        "Type":"AWS::EC2::Instance","PhysicalResourceId":"other-id","Properties":cdk_properties,
    }}})
    .to_string();
    let cdk_files = [ArtifactFile {
        path: "template.json",
        bytes: cdk_template.as_bytes(),
    }];
    let cdk_manifest = br#"{"artifacts":{"Stack":{"type":"aws:cloudformation:stack","properties":{"templateFile":"template.json"}}}}"#;

    let mut tf_attributes = Map::new();
    tf_attributes.extend(nested(&fixture.property, value.clone()));
    let terraform = serde_json::to_vec(&json!({
        "version":4,"serial":7,"lineage":"L",
        "resources":[{"mode":"managed","type":"aws_instance","name":"bucket","provider":"hashicorp/aws",
            "instances":[{"index_key":0,"schema_version":0,"id":"other-id","attributes":tf_attributes}]}]
    }))?;

    let mut pulumi_inputs = Map::new();
    pulumi_inputs.extend(nested(&fixture.property, value));
    let pulumi = serde_json::to_vec(&json!({
        "version":3,
        "deployment":{"resources":[{"urn":"urn:pulumi:dev::project::aws:ec2/instance:Instance::bucket",
            "type":"aws:ec2/instance:Instance","custom":true,"id":"other-id","inputs":pulumi_inputs}]}
    }))?;
    assert_eq!(
        compare_declared_configurations(
            &DeploymentScopedPreview::from_unbound_input(
                DeclaredConfigPreviewInput::CloudFormation(cfn.as_bytes())
            ),
            ConfigComparisonInput {
                declaration_endpoints: &[fixture.endpoint],
                properties: &[fixture.property.as_str()],
                observations: &[&fixture.observation],
                index: &index,
                catalog: &fixture.catalog,
            },
        )?
        .comparisons()
        .first()
        .ok_or("unbound CloudFormation result absent")?
        .result(),
        &PropertyResult::Unknown(ComparisonUnknownReason::DeclarationScopeUnbound),
    );
    let inputs = [
        DeclaredConfigPreviewInput::Cdk {
            manifest: cdk_manifest,
            files: &cdk_files,
        },
        DeclaredConfigPreviewInput::Terraform(&terraform),
        DeclaredConfigPreviewInput::OpenTofu(&terraform),
        DeclaredConfigPreviewInput::Pulumi(&pulumi),
    ];
    for input in inputs {
        assert_eq!(
            compare_input(
                input,
                fixture.endpoint,
                &fixture.property,
                &[&fixture.observation],
                &index,
                &fixture.catalog
            )
            .await?,
            PropertyResult::Unknown(ComparisonUnknownReason::DeclarationScopeUnbound),
        );
    }
    Ok(())
}

#[tokio::test]
async fn cdk_declared_environment_scope_matches_and_rejects_invalid_or_cross_account()
-> Result<(), Box<dyn Error>> {
    let fixture = scalar_fixture(Some(RESOURCE_ID), true)?;
    verified_index!(file, directory, entries, evidence, native, outcome; fixture.endpoint, &fixture.reference_observation);
    let outcomes = [outcome];
    let complete = [ScopeOutcome::Complete];
    let scope = ScopeEvidence::new(fixture.endpoint, 1, &complete, &outcomes[0])?
        .with_native_authority(&native, 0)?;
    let index = EdgeIndex::build_with_scope_evidence(&outcomes, std::slice::from_ref(&scope))?;
    let mut properties = Map::new();
    properties.extend(nested(
        &fixture.property,
        scalar_fixture_value(fixture.scalar, true)?,
    ));
    let template = json!({"Resources":{"Bucket":{
        "Type":"AWS::EC2::Instance",
        "PhysicalResourceId":RESOURCE_ID,
        "Properties":properties,
    }}})
    .to_string();
    let cdk_manifest = br#"{"artifacts":{"Stack":{"type":"aws:cloudformation:stack","environment":"aws://123456789012/us-east-1","properties":{"templateFile":"template.json"}}}}"#;
    let files = [ArtifactFile {
        path: "template.json",
        bytes: template.as_bytes(),
    }];
    assert_eq!(
        compare_input(
            DeclaredConfigPreviewInput::Cdk {
                manifest: cdk_manifest,
                files: &files
            },
            fixture.endpoint,
            &fixture.property,
            &[&fixture.observation],
            &index,
            &fixture.catalog,
        )
        .await?,
        PropertyResult::Match,
    );
    let wrong_scope = Endpoint::new(
        "210987654321",
        REGION,
        fixture.endpoint.kind(),
        fixture.endpoint.id(),
    )?;
    assert_eq!(
        compare_input(
            DeclaredConfigPreviewInput::Cdk {
                manifest: cdk_manifest,
                files: &files
            },
            wrong_scope,
            &fixture.property,
            &[&fixture.observation],
            &index,
            &fixture.catalog,
        )
        .await?,
        PropertyResult::Unknown(ComparisonUnknownReason::DeclarationScopeMismatch),
    );
    let invalid_manifest = br#"{"artifacts":{"Stack":{"type":"aws:cloudformation:stack","environment":"aws://bad/us-east-1","properties":{"templateFile":"template.json"}}}}"#;
    assert_eq!(
        compare_input(
            DeclaredConfigPreviewInput::Cdk {
                manifest: invalid_manifest,
                files: &files
            },
            fixture.endpoint,
            &fixture.property,
            &[&fixture.observation],
            &index,
            &fixture.catalog,
        )
        .await?,
        PropertyResult::Unknown(ComparisonUnknownReason::DeclarationScopeInvalid),
    );
    Ok(())
}

#[tokio::test]
async fn pulumi_custom_identity_requires_authoritative_deployment_scope()
-> Result<(), Box<dyn Error>> {
    let fixture = scalar_fixture(Some(RESOURCE_ID), true)?;
    verified_index!(file, directory, entries, evidence, native, outcome; fixture.endpoint, &fixture.reference_observation);
    let outcomes = [outcome];
    let complete = [ScopeOutcome::Complete];
    let scope = ScopeEvidence::new(fixture.endpoint, 1, &complete, &outcomes[0])?
        .with_native_authority(&native, 0)?;
    let index = EdgeIndex::build_with_scope_evidence(&outcomes, std::slice::from_ref(&scope))?;
    let source = |custom, value| {
        let mut inputs = Map::new();
        inputs.extend(nested(&fixture.property, value));
        json!({
            "version": 3,
            "deployment": { "resources": [{
                "urn": "urn:pulumi:dev::project::aws:ec2/instance:Instance::bucket",
                "type": "aws:ec2/instance:Instance",
                "custom": custom,
                "id": RESOURCE_ID,
                "inputs": inputs
            }] }
        })
        .to_string()
    };
    let matching = source(true, scalar_fixture_value(fixture.scalar, true)?);
    assert_eq!(
        compare_input(
            DeclaredConfigPreviewInput::Pulumi(matching.as_bytes()),
            fixture.endpoint,
            &fixture.property,
            &[&fixture.observation],
            &index,
            &fixture.catalog,
        )
        .await?,
        PropertyResult::Unknown(ComparisonUnknownReason::DeclarationScopeUnbound),
    );
    let mismatched = source(true, scalar_fixture_value(fixture.scalar, false)?);
    assert_eq!(
        compare_input(
            DeclaredConfigPreviewInput::Pulumi(mismatched.as_bytes()),
            fixture.endpoint,
            &fixture.property,
            &[&fixture.observation],
            &index,
            &fixture.catalog,
        )
        .await?,
        PropertyResult::Unknown(ComparisonUnknownReason::DeclarationScopeUnbound),
    );
    let component = source(false, scalar_fixture_value(fixture.scalar, true)?);
    assert_eq!(
        compare_input(
            DeclaredConfigPreviewInput::Pulumi(component.as_bytes()),
            fixture.endpoint,
            &fixture.property,
            &[&fixture.observation],
            &index,
            &fixture.catalog,
        )
        .await?,
        PropertyResult::Unknown(ComparisonUnknownReason::DeclarationScopeUnbound),
    );
    Ok(())
}

#[tokio::test]
async fn provider_bound_arn_scope_matches_mismatches_and_recovers() -> Result<(), Box<dyn Error>> {
    let matching = ec2_arn_fixture(true)?;
    verified_index!(file, directory, entries, evidence, native, outcome; matching.endpoint, &matching.reference_observation);
    let outcomes = [outcome];
    let complete = [ScopeOutcome::Complete];
    let scope = ScopeEvidence::new(matching.endpoint, 1, &complete, &outcomes[0])?
        .with_native_authority(&native, 0)?;
    let index = EdgeIndex::build_with_scope_evidence(&outcomes, std::slice::from_ref(&scope))?;
    let observations = [&matching.observation];
    let properties = [matching.property.as_str()];
    let make_pulumi = |id: &str, value: serde_json::Value| {
        let mut inputs = Map::new();
        inputs.extend(nested(&matching.property, value));
        json!({"version":3,"deployment":{"resources":[{
            "urn":"urn:pulumi:dev::project::aws:ec2/instance:Instance::instance",
            "type":"aws:ec2/instance:Instance","custom":true,"id":id,"inputs":inputs
        }]}})
        .to_string()
    };
    let matching_source = make_pulumi(
        ARN_RESOURCE_ID,
        scalar_fixture_value(matching.scalar, true)?,
    );
    let compare = |source: &str, endpoint: Endpoint<'_>| {
        let preview = DeploymentScopedPreview::from_unbound_input(
            DeclaredConfigPreviewInput::Pulumi(source.as_bytes()),
        );
        compare_declared_configurations(
            &preview,
            ConfigComparisonInput {
                declaration_endpoints: &[endpoint],
                properties: &properties,
                observations: &observations,
                index: &index,
                catalog: &matching.catalog,
            },
        )
    };
    let report = compare(&matching_source, matching.endpoint)?;
    assert_eq!(
        report
            .comparisons()
            .first()
            .ok_or("ARN-bound result absent")?
            .result(),
        &PropertyResult::Match
    );
    let other_account = Endpoint::new(
        "210987654321",
        REGION,
        matching.endpoint.kind(),
        ARN_RESOURCE_ID,
    )?;
    let mismatch = compare(&matching_source, other_account)?;
    assert_eq!(
        mismatch
            .comparisons()
            .first()
            .ok_or("cross-account result absent")?
            .result(),
        &PropertyResult::Unknown(ComparisonUnknownReason::DeclarationScopeMismatch)
    );
    let invalid_source = make_pulumi(
        "arn:aws:unknown:us-east-1:123456789012:thing/id",
        scalar_fixture_value(matching.scalar, true)?,
    );
    let invalid = compare(&invalid_source, matching.endpoint)?;
    assert_eq!(
        invalid
            .comparisons()
            .first()
            .ok_or("invalid ARN result absent")?
            .result(),
        &PropertyResult::Unknown(ComparisonUnknownReason::DeclarationScopeInvalid)
    );
    let mismatched_source = make_pulumi(
        ARN_RESOURCE_ID,
        scalar_fixture_value(matching.scalar, false)?,
    );
    let mismatched = compare(&mismatched_source, matching.endpoint)?;
    assert_eq!(
        mismatched
            .comparisons()
            .first()
            .ok_or("mismatch result absent")?
            .result(),
        &PropertyResult::Mismatch
    );
    let recovered = compare(&matching_source, matching.endpoint)?;
    assert_eq!(
        recovered
            .comparisons()
            .first()
            .ok_or("recovery result absent")?
            .result(),
        &PropertyResult::Match
    );
    Ok(())
}
