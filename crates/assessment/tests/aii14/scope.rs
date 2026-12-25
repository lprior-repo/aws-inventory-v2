use super::*;

#[tokio::test]
async fn deployment_scope_is_required_and_bound_to_the_actual_endpoint()
-> Result<(), Box<dyn Error>> {
    let fixture = scalar_fixture(Some(RESOURCE_ID), true)?;
    verified_index!(file, directory, entries, evidence, native, outcome; fixture.endpoint, &fixture.reference_observation);
    let outcomes = [outcome];
    let complete = [ScopeOutcome::Complete];
    let scope_evidence = ScopeEvidence::new(fixture.endpoint, 1, &complete, &outcomes[0])?
        .with_native_authority(&native, 0)?;
    let index =
        EdgeIndex::build_with_scope_evidence(&outcomes, std::slice::from_ref(&scope_evidence))?;
    let observations = [&fixture.observation];
    let properties = [fixture.property.as_str()];
    let input = DeclaredConfigPreviewInput::CloudFormation(fixture.source.as_bytes());
    let scoped = scoped_preview(input).await?;

    let display_only = preview_declared_configurations(input)?;
    assert_eq!(
        display_only
            .first()
            .ok_or("unbound declaration absent")?
            .declaration_id(),
        "Bucket"
    );
    let unbound = DeploymentScopedPreview::from_unbound_input(input);
    compare_into!(
        unbound_report,
        &unbound,
        &[fixture.endpoint],
        &properties,
        &observations,
        &index,
        &fixture.catalog,
    );
    let unbound_report = unbound_report?;
    assert_eq!(
        unbound_report
            .comparisons()
            .first()
            .ok_or("unbound comparison result absent")?
            .result(),
        &PropertyResult::Unknown(ComparisonUnknownReason::DeclarationScopeUnbound),
    );
    assert_eq!(unbound_report.counts().conflict(), 0);
    assert_eq!(unbound_report.counts().evidence(), 0);

    let wrong_account = Endpoint::new("210987654321", REGION, "AWS::EC2::Instance", RESOURCE_ID)?;
    let wrong_region = Endpoint::new(ACCOUNT, "us-west-2", "AWS::EC2::Instance", RESOURCE_ID)?;
    compare_into!(
        wrong_account_report,
        &scoped,
        &[wrong_account],
        &properties,
        &observations,
        &index,
        &fixture.catalog,
    );
    let wrong_account_report = wrong_account_report?;
    let wrong_account_comparison = wrong_account_report
        .comparisons()
        .first()
        .ok_or("account scope result absent")?;
    assert_eq!(
        wrong_account_comparison.result(),
        &PropertyResult::Unknown(ComparisonUnknownReason::DeclarationScopeMismatch)
    );
    assert!(wrong_account_comparison.observation().is_none());
    let wrong_region_report = compare_captured_batch(
        fixture.source.as_bytes(),
        &["Bucket=bucket-1"],
        &[wrong_region],
        &properties,
        &observations,
        &index,
        &fixture.catalog,
    )
    .await?;
    let wrong_region_comparison = wrong_region_report
        .comparisons()
        .first()
        .ok_or("region scope result absent")?;
    assert_eq!(
        wrong_region_comparison.result(),
        &PropertyResult::Unknown(ComparisonUnknownReason::DeclarationScopeMismatch)
    );
    assert!(wrong_region_comparison.observation().is_none());
    assert_eq!(wrong_account_report.counts().conflict(), 0);
    assert_eq!(wrong_account_report.counts().evidence(), 0);
    assert_eq!(wrong_region_report.counts().conflict(), 0);
    assert_eq!(wrong_region_report.counts().evidence(), 0);

    compare_into!(
        recovered,
        &scoped,
        &[fixture.endpoint],
        &properties,
        &observations,
        &index,
        &fixture.catalog,
    );
    let recovered = recovered?;
    assert_eq!(
        recovered
            .comparisons()
            .first()
            .ok_or("scoped recovery result absent")?
            .result(),
        &PropertyResult::Match,
    );

    Ok(())
}

#[test]
fn terraform_vpc_type_mapping_reaches_the_public_comparison() -> Result<(), Box<dyn Error>> {
    let catalog = RuntimeCatalog::from_bytes(CATALOG)?;
    let (path, scalar, property) = leaf_column(&catalog, "AWS::EC2::VPC", &SUPPORTED_SCALARS)?;
    let id = "arn:aws:ec2:us-east-1:123456789012:vpc/vpc-12345678";
    let endpoint = Endpoint::new(ACCOUNT, REGION, "AWS::EC2::VPC", id)?;
    let value = scalar_fixture_value(scalar, true)?;
    let source = serde_json::to_vec(&json!({
        "version":4,"serial":7,"lineage":"L",
        "resources":[{"mode":"managed","type":"aws_vpc","name":"primary","provider":"hashicorp/aws",
            "instances":[{"index_key":0,"schema_version":0,"id":id,"attributes":serde_json::Value::Object(nested(&property, value.clone()))}]}]
    }))?;
    let observation = Observation::new(
        endpoint.resource_key()?,
        scalar_inventory_record(&path, scalar, value.clone())?,
        &Exclusions::none(),
        None,
    )?;
    let reference = Observation::new(
        endpoint.resource_key()?,
        inventory_core::record::scalar_record(ValueRef::Text(id))?,
        &Exclusions::none(),
        None,
    )?;
    verified_index!(file, directory, entries, evidence, native, outcome; endpoint, &reference);
    let outcomes = [outcome];
    let complete = [ScopeOutcome::Complete];
    let scope = ScopeEvidence::new(endpoint, 1, &complete, &outcomes[0])?
        .with_native_authority(&native, 0)?;
    let index = EdgeIndex::build_with_scope_evidence(&outcomes, std::slice::from_ref(&scope))?;
    let preview =
        DeploymentScopedPreview::from_unbound_input(DeclaredConfigPreviewInput::Terraform(&source));
    compare_into!(
        report,
        &preview,
        &[endpoint],
        &[property.as_str()],
        &[&observation],
        &index,
        &catalog,
    );
    let report = report?;
    assert_eq!(
        report
            .comparisons()
            .first()
            .ok_or("VPC comparison is absent")?
            .result(),
        &PropertyResult::Unknown(ComparisonUnknownReason::Declaration(
            inventory_assessment::iac::declared_config::UnknownReason::UnsupportedExpression,
        ))
    );

    let incompatible = serde_json::to_vec(&json!({
        "version":4,"serial":7,"lineage":"L",
        "resources":[{"mode":"managed","type":"aws_db_instance","name":"primary","provider":"hashicorp/aws",
            "instances":[{"index_key":0,"schema_version":0,"id":id,"attributes":serde_json::Value::Object(nested(&property, value.clone()))}]}]
    }))?;
    let wrong_preview = DeploymentScopedPreview::from_unbound_input(
        DeclaredConfigPreviewInput::Terraform(&incompatible),
    );
    compare_into!(
        wrong_report,
        &wrong_preview,
        &[endpoint],
        &[property.as_str()],
        &[&observation],
        &index,
        &catalog,
    );
    let wrong_report = wrong_report?;
    let wrong_comparison = wrong_report
        .comparisons()
        .first()
        .ok_or("incompatible Terraform comparison is absent")?;
    assert_eq!(
        wrong_comparison.result(),
        &PropertyResult::Unknown(ComparisonUnknownReason::DeclarationScopeInvalid)
    );
    assert!(wrong_comparison.observation().is_none());
    assert_eq!(wrong_report.counts().conflict(), 0);

    Ok(())
}
#[tokio::test]
async fn incompatible_declared_resource_type_never_conflicts() -> Result<(), Box<dyn Error>> {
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
    let wrong_type = json!({"Resources":{"Bucket":{
        "Type":"AWS::SQS::Queue","PhysicalResourceId":RESOURCE_ID,"Properties":properties,
    }}})
    .to_string();
    let preview =
        capture_template_with_resources(wrong_type.as_bytes(), &["Bucket=bucket-1"]).await?;
    compare_into!(
        report,
        &preview,
        &[fixture.endpoint],
        &[fixture.property.as_str()],
        &[&fixture.observation],
        &index,
        &fixture.catalog,
    );
    let report = report?;
    let comparison = report
        .comparisons()
        .first()
        .ok_or("incompatible type result absent")?;
    assert_eq!(
        comparison.result(),
        &PropertyResult::Unknown(ComparisonUnknownReason::IncomparableType)
    );
    assert_eq!(report.counts().conflict(), 0);
    assert!(comparison.observation().is_none());
    Ok(())
}

#[tokio::test]
async fn explicit_null_is_unknown_against_non_null_inventory() -> Result<(), Box<dyn Error>> {
    let fixture = scalar_fixture(Some(RESOURCE_ID), true)?;
    verified_index!(file, directory, entries, evidence, native, outcome; fixture.endpoint, &fixture.reference_observation);
    let outcomes = [outcome];
    let complete = [ScopeOutcome::Complete];
    let scope = ScopeEvidence::new(fixture.endpoint, 1, &complete, &outcomes[0])?
        .with_native_authority(&native, 0)?;
    let index = EdgeIndex::build_with_scope_evidence(&outcomes, std::slice::from_ref(&scope))?;
    let source = json!({"Resources":{"Bucket":{
        "Type":"AWS::EC2::Instance","PhysicalResourceId":RESOURCE_ID,
        "Properties":{(fixture.property.as_str()):serde_json::Value::Null},
    }}})
    .to_string();
    let preview = capture_template_with_resources(source.as_bytes(), &["Bucket=bucket-1"]).await?;
    compare_into!(
        report,
        &preview,
        &[fixture.endpoint],
        &[fixture.property.as_str()],
        &[&fixture.observation],
        &index,
        &fixture.catalog,
    );
    let report = report?;
    let comparison = report
        .comparisons()
        .first()
        .ok_or("explicit null result absent")?;
    assert_eq!(
        comparison.result(),
        &PropertyResult::Unknown(ComparisonUnknownReason::IncomparableType)
    );
    assert!(comparison.observation().is_none());
    Ok(())
}
#[tokio::test]
async fn incomplete_edge_states_preserve_typed_unknown_causes() -> Result<(), Box<dyn Error>> {
    let fixture = scalar_fixture(Some(RESOURCE_ID), true)?;
    verified_index!(file, directory, entries, evidence, native, outcome; fixture.endpoint, &fixture.reference_observation);
    let outcomes = [outcome];
    let observations = [&fixture.observation];
    let unresolved_target = Reference::new(
        fixture.endpoint.account(),
        fixture.endpoint.region(),
        fixture.endpoint.kind(),
        RelationTargetMode::SelectedRootText,
        &[],
        fixture.endpoint.id(),
        &[fixture.endpoint.kind()],
    )?;
    let unresolved_outcome = ReferenceOutcome::unresolved(
        fixture.endpoint,
        "attached-to",
        EdgeSource::ReviewedRule,
        unresolved_target,
        EVIDENCE_KEYS,
    )?;
    let unresolved_outcomes = [unresolved_outcome];
    let unresolved_index = EdgeIndex::build(&unresolved_outcomes)?;
    let unresolved_scope = capture_template(fixture.source.as_bytes()).await?;
    compare_into!(
        unresolved,
        &unresolved_scope,
        &[fixture.endpoint],
        &[fixture.property.as_str()],
        &observations,
        &unresolved_index,
        &fixture.catalog,
    );
    let unresolved = unresolved?;
    assert_eq!(
        unresolved
            .comparisons()
            .first()
            .ok_or("unresolved result absent")?
            .result(),
        &PropertyResult::Unknown(ComparisonUnknownReason::UnresolvedReference)
    );
    let no_scope_index = EdgeIndex::build(&outcomes)?;
    compare_into!(
        no_scope,
        &unresolved_scope,
        &[fixture.endpoint],
        &[fixture.property.as_str()],
        &observations,
        &no_scope_index,
        &fixture.catalog,
    );
    let no_scope = no_scope?;
    assert_eq!(
        no_scope
            .comparisons()
            .first()
            .ok_or("missing scope result absent")?
            .result(),
        &PropertyResult::Unknown(ComparisonUnknownReason::ScopeEvidenceMissing)
    );
    let partial_outcomes = [ScopeOutcome::Partial];
    let partial_scope = ScopeEvidence::for_target(fixture.endpoint, 1, &partial_outcomes)?;
    let partial_index =
        EdgeIndex::build_with_scope_evidence(&outcomes, std::slice::from_ref(&partial_scope))?;
    compare_into!(
        partial,
        &unresolved_scope,
        &[fixture.endpoint],
        &[fixture.property.as_str()],
        &observations,
        &partial_index,
        &fixture.catalog,
    );
    let partial = partial?;
    assert_eq!(
        partial
            .comparisons()
            .first()
            .ok_or("partial result absent")?
            .result(),
        &PropertyResult::Unknown(ComparisonUnknownReason::IncompleteEvidence)
    );
    let complete = [ScopeOutcome::Complete];
    let scope = ScopeEvidence::new(fixture.endpoint, 1, &complete, &outcomes[0])?
        .with_native_authority(&native, 0)?;
    let complete_index =
        EdgeIndex::build_with_scope_evidence(&outcomes, std::slice::from_ref(&scope))?;
    compare_into!(
        complete_result,
        &unresolved_scope,
        &[fixture.endpoint],
        &[fixture.property.as_str()],
        &observations,
        &complete_index,
        &fixture.catalog,
    );
    let complete_result = complete_result?;
    assert_eq!(
        complete_result
            .comparisons()
            .first()
            .ok_or("complete result absent")?
            .result(),
        &PropertyResult::Match
    );
    let boundary = vec![fixture.property.as_str(); 4096];
    compare_into!(
        accepted,
        &unresolved_scope,
        &[fixture.endpoint],
        &boundary,
        &observations,
        &complete_index,
        &fixture.catalog,
    );
    let accepted = accepted?;
    assert_eq!(accepted.comparisons().len(), 4096);
    let oversized_properties = vec![boundary.as_slice(), &[fixture.property.as_str()]].concat();
    compare_into!(
        oversized,
        &unresolved_scope,
        &[fixture.endpoint],
        &oversized_properties,
        &observations,
        &complete_index,
        &fixture.catalog,
    );
    assert!(matches!(
        oversized,
        Err(inventory_assessment::iac::config_comparison::ConfigComparisonError::PropertyCountLimitExceeded),
    ));
    Ok(())
}

#[tokio::test]
async fn incomplete_scope_and_sensitive_declaration_remain_unknown() -> Result<(), Box<dyn Error>> {
    let fixture = scalar_fixture(Some(RESOURCE_ID), true)?;
    verified_index!(file, directory, entries, evidence, native, outcome; fixture.endpoint, &fixture.reference_observation);
    let outcomes = [outcome];
    let partial_outcomes = [ScopeOutcome::Partial];
    let partial_scope = ScopeEvidence::for_target(fixture.endpoint, 1, &partial_outcomes)?;
    let partial_index =
        EdgeIndex::build_with_scope_evidence(&outcomes, std::slice::from_ref(&partial_scope))?;
    let partial_preview = capture_template(fixture.source.as_bytes()).await?;
    compare_into!(
        partial,
        &partial_preview,
        &[fixture.endpoint],
        &[fixture.property.as_str()],
        &[&fixture.observation],
        &partial_index,
        &fixture.catalog,
    );
    let partial = partial?;
    assert_eq!(
        partial
            .comparisons()
            .first()
            .ok_or("partial comparison absent")?
            .result(),
        &PropertyResult::Unknown(ComparisonUnknownReason::IncompleteEvidence)
    );
    let complete = [ScopeOutcome::Complete];
    let native_authority = NativeAuthorityEvidence::new(&evidence)?;
    let scope = ScopeEvidence::new(fixture.endpoint, 1, &complete, &outcomes[0])?
        .with_native_authority(&native_authority, 0)?;
    let complete_index =
        EdgeIndex::build_with_scope_evidence(&outcomes, std::slice::from_ref(&scope))?;
    let pulumi_inputs = Map::from_iter([(
        fixture.property.clone(),
        json!({"4dabf18193072939515e22adb298388d":"1b47061264138c4ac30d75fd1eb44270","value":"aii14-secret-marker"}),
    )]);
    let pulumi = json!({"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::project::aws:ec2/instance:Instance::bucket","type":"aws:ec2/instance:Instance","id":RESOURCE_ID,"inputs":pulumi_inputs}]}}).to_string();
    let pulumi_preview = DeploymentScopedPreview::from_unbound_input(
        DeclaredConfigPreviewInput::Pulumi(pulumi.as_bytes()),
    );
    compare_into!(
        secret_report,
        &pulumi_preview,
        &[fixture.endpoint],
        &[fixture.property.as_str()],
        &[&fixture.observation],
        &complete_index,
        &fixture.catalog,
    );
    let secret_report = secret_report?;
    let secret_result = secret_report
        .comparisons()
        .first()
        .ok_or("sensitive result absent")?;
    assert_eq!(
        secret_result.result(),
        &PropertyResult::Unknown(ComparisonUnknownReason::DeclarationScopeUnbound)
    );
    assert!(!format!("{pulumi_preview:?}").contains("aii14-secret-marker"));
    let complete_preview = partial_preview;
    compare_into!(
        complete,
        &complete_preview,
        &[fixture.endpoint],
        &[fixture.property.as_str()],
        &[&fixture.observation],
        &complete_index,
        &fixture.catalog,
    );
    let complete = complete?;
    assert_eq!(
        complete
            .comparisons()
            .first()
            .ok_or("complete comparison absent")?
            .result(),
        &PropertyResult::Match
    );
    drop((file, directory, entries));
    Ok(())
}
