use super::*;

#[tokio::test]
async fn report_aggregates_mismatch_and_unknown_after_successful_comparison()
-> Result<(), Box<dyn Error>> {
    let fixture = scalar_fixture(Some(RESOURCE_ID), true)?;
    verified_index!(file, directory, entries, evidence, native, outcome; fixture.endpoint, &fixture.reference_observation);
    let outcomes = [outcome];
    let complete = [ScopeOutcome::Complete];
    let scope = ScopeEvidence::new(fixture.endpoint, 1, &complete, &outcomes[0])?
        .with_native_authority(&native, 0)?;
    let index = EdgeIndex::build_with_scope_evidence(&outcomes, std::slice::from_ref(&scope))?;
    let matching_input = capture_template(fixture.source.as_bytes()).await?;
    compare_into!(
        matching,
        &matching_input,
        &[fixture.endpoint],
        &[fixture.property.as_str()],
        &[&fixture.observation],
        &index,
        &fixture.catalog,
    );
    let matching = matching?;
    assert_eq!(matching.counts().evidence(), 1);
    assert!(
        matching
            .comparisons()
            .iter()
            .all(|comparison| comparison.source_key().is_none())
    );
    assert_eq!(matching.counts().conflict(), 0);

    let mismatched_source = scalar_preview(
        Some(RESOURCE_ID),
        &fixture.property,
        scalar_fixture_value(fixture.scalar, false)?,
    )?;
    let mismatched_input = capture_template(mismatched_source.as_bytes()).await?;
    compare_into!(
        report,
        &mismatched_input,
        &[fixture.endpoint],
        &[fixture.property.as_str(), "not_documented"],
        &[&fixture.observation],
        &index,
        &fixture.catalog,
    );
    let report = report?;
    let [mismatch, unknown] = report.comparisons() else {
        return Err("expected mismatch and unknown results".into());
    };
    assert_eq!(mismatch.result(), &PropertyResult::Mismatch);
    assert_eq!(
        unknown.result(),
        &PropertyResult::Unknown(ComparisonUnknownReason::UndocumentedProperty)
    );
    assert!(
        mismatch
            .observation()
            .is_some_and(|observation| core::ptr::eq(observation, &fixture.observation))
    );
    assert!(unknown.observation().is_none());
    assert_eq!(report.counts().evidence(), 1);
    assert_eq!(report.counts().conflict(), 1);
    assert_eq!(report.counts().unknown(), 1);
    assert_eq!(report.counts().missing(), 0);
    Ok(())
}

#[tokio::test]
async fn missing_inventory_fact_recovers_without_stale_result() -> Result<(), Box<dyn Error>> {
    let fixture = scalar_fixture(Some(RESOURCE_ID), true)?;
    verified_index!(file, directory, entries, evidence, native, outcome; fixture.endpoint, &fixture.reference_observation);
    let outcomes = [outcome];
    let complete = [ScopeOutcome::Complete];
    let scope = ScopeEvidence::new(fixture.endpoint, 1, &complete, &outcomes[0])?
        .with_native_authority(&native, 0)?;
    let index = EdgeIndex::build_with_scope_evidence(&outcomes, std::slice::from_ref(&scope))?;
    let properties = [fixture.property.as_str()];
    let scoped = capture_template(fixture.source.as_bytes()).await?;
    compare_into!(
        missing,
        &scoped,
        &[fixture.endpoint],
        &properties,
        &[],
        &index,
        &fixture.catalog
    );
    let missing = missing?;
    assert_eq!(missing.counts().unknown(), 1);
    assert_eq!(missing.counts().missing(), 1);
    assert_eq!(
        missing
            .comparisons()
            .first()
            .ok_or("missing result absent")?
            .result(),
        &PropertyResult::Unknown(ComparisonUnknownReason::MissingInventoryFact),
    );
    assert!(
        missing
            .comparisons()
            .first()
            .is_some_and(|comparison| comparison.observation().is_none())
    );
    compare_into!(
        invalid,
        &scoped,
        &[fixture.endpoint],
        &["invalid..path"],
        &[],
        &index,
        &fixture.catalog
    );
    assert!(matches!(
        invalid,
        Err(inventory_assessment::iac::config_comparison::ConfigComparisonError::Declaration(_))
    ));
    compare_into!(
        recovered,
        &scoped,
        &[fixture.endpoint],
        &properties,
        &[&fixture.observation],
        &index,
        &fixture.catalog,
    );
    let recovered = recovered?;
    assert_eq!(recovered.counts().evidence(), 1);
    assert_eq!(recovered.counts().missing(), 0);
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

#[tokio::test]
async fn missing_duplicate_and_nonmatching_ids_are_unknown() -> Result<(), Box<dyn Error>> {
    let absent = scalar_fixture(None, true)?;
    let empty_index = EdgeIndex::build(&[])?;
    let absent_preview = capture_template_with_resources(absent.source.as_bytes(), &[]).await?;
    compare_into!(
        absent_result,
        &absent_preview,
        &[absent.endpoint],
        &[absent.property.as_str()],
        &[&absent.observation],
        &empty_index,
        &absent.catalog,
    );
    let absent_result = absent_result?;
    assert_eq!(
        absent_result
            .comparisons()
            .first()
            .ok_or("absent identity result missing")?
            .result(),
        &PropertyResult::Unknown(ComparisonUnknownReason::DeclarationIdentityMissing)
    );
    assert_eq!(absent_result.counts().unknown(), 1);
    assert_eq!(absent_result.counts().missing(), 1);

    let identified = scalar_fixture(Some(RESOURCE_ID), true)?;
    let duplicate = Observation::new(
        identified.observation.key().clone(),
        identified.observation.record().clone(),
        &Exclusions::none(),
        None,
    )?;
    let preview = capture_template(identified.source.as_bytes()).await?;
    compare_into!(
        ambiguous,
        &preview,
        &[identified.endpoint],
        &[identified.property.as_str()],
        &[&identified.observation, &duplicate],
        &empty_index,
        &identified.catalog,
    );
    let ambiguous = ambiguous?;
    assert_eq!(
        ambiguous
            .comparisons()
            .first()
            .ok_or("ambiguous identity result absent")?
            .result(),
        &PropertyResult::Unknown(ComparisonUnknownReason::DeclarationIdentityAmbiguous)
    );
    assert!(
        ambiguous
            .comparisons()
            .first()
            .is_some_and(|comparison| comparison.observation().is_none())
    );

    let wrong_scope = Endpoint::new("210987654321", REGION, "AWS::EC2::Instance", RESOURCE_ID)?;
    let mismatched = Observation::new(
        wrong_scope.resource_key()?,
        identified.observation.record().clone(),
        &Exclusions::none(),
        None,
    )?;
    compare_into!(
        mismatch,
        &preview,
        &[identified.endpoint],
        &[identified.property.as_str()],
        &[&mismatched],
        &empty_index,
        &identified.catalog,
    );
    let mismatch = mismatch?;
    assert_eq!(
        mismatch
            .comparisons()
            .first()
            .ok_or("identity mismatch result absent")?
            .result(),
        &PropertyResult::Unknown(ComparisonUnknownReason::DeclarationIdentityMismatch)
    );
    compare_into!(
        stale,
        &preview,
        &[identified.endpoint],
        &[identified.property.as_str()],
        &[&identified.observation],
        &empty_index,
        &identified.catalog,
    );
    let stale = stale?;
    assert_eq!(
        stale
            .comparisons()
            .first()
            .ok_or("stale evidence result absent")?
            .result(),
        &PropertyResult::Unknown(ComparisonUnknownReason::ScopeEvidenceMissing)
    );

    let different_id = Endpoint::new(ACCOUNT, REGION, "AWS::EC2::Instance", "different-bucket")?;
    let different_observation = Observation::new(
        different_id.resource_key()?,
        identified.observation.record().clone(),
        &Exclusions::none(),
        None,
    )?;
    compare_into!(
        missing,
        &preview,
        &[identified.endpoint],
        &[identified.property.as_str()],
        &[&different_observation],
        &empty_index,
        &identified.catalog,
    );
    let missing = missing?;
    assert_eq!(
        missing
            .comparisons()
            .first()
            .ok_or("missing inventory result absent")?
            .result(),
        &PropertyResult::Unknown(ComparisonUnknownReason::MissingInventoryFact)
    );
    Ok(())
}
