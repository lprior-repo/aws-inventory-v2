use super::*;

#[tokio::test]
async fn accepted_comparison_is_followed_by_unknown_then_recovery() -> Result<(), Box<dyn Error>> {
    let fixture = scalar_fixture(Some(RESOURCE_ID), true)?;
    verified_index!(file, directory, entries, evidence, native, outcome; fixture.endpoint, &fixture.reference_observation);
    let outcomes = [outcome];
    let complete = [ScopeOutcome::Complete];
    let scope = ScopeEvidence::new(fixture.endpoint, 1, &complete, &outcomes[0])?
        .with_native_authority(&native, 0)?;
    let index = EdgeIndex::build_with_scope_evidence(&outcomes, std::slice::from_ref(&scope))?;
    let input = DeclaredConfigPreviewInput::CloudFormation(fixture.source.as_bytes());
    let valid = scoped_preview(input).await?;
    compare_into!(
        accepted,
        &valid,
        &[fixture.endpoint],
        &[fixture.property.as_str()],
        &[&fixture.observation],
        &index,
        &fixture.catalog,
    );
    let accepted = accepted?;
    assert_eq!(
        accepted
            .comparisons()
            .first()
            .ok_or("accepted comparison absent")?
            .result(),
        &PropertyResult::Match
    );
    assert!(core::ptr::eq(
        accepted
            .comparisons()
            .first()
            .and_then(|comparison| comparison.observation())
            .ok_or("accepted evidence absent")?,
        &fixture.observation,
    ));

    let unbound = DeploymentScopedPreview::from_unbound_input(input);
    compare_into!(
        adverse,
        &unbound,
        &[fixture.endpoint],
        &[fixture.property.as_str()],
        &[&fixture.observation],
        &index,
        &fixture.catalog,
    );
    let adverse = adverse?;
    assert_eq!(
        adverse
            .comparisons()
            .first()
            .ok_or("adverse comparison absent")?
            .result(),
        &PropertyResult::Unknown(ComparisonUnknownReason::DeclarationScopeUnbound)
    );
    assert!(
        adverse
            .comparisons()
            .first()
            .is_some_and(|comparison| comparison.observation().is_none())
    );
    assert_eq!(adverse.counts().evidence(), 0);
    assert_eq!(adverse.counts().conflict(), 0);

    compare_into!(
        recovered,
        &valid,
        &[fixture.endpoint],
        &[fixture.property.as_str()],
        &[&fixture.observation],
        &index,
        &fixture.catalog,
    );
    let recovered = recovered?;
    assert_eq!(
        recovered
            .comparisons()
            .first()
            .ok_or("recovered comparison absent")?
            .result(),
        &PropertyResult::Match
    );
    assert_eq!(recovered.counts().evidence(), 1);
    Ok(())
}
