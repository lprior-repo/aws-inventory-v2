use super::*;

fn resource_keys(count: usize) -> Result<Vec<ResourceKey>, Box<dyn Error>> {
    (0..count)
        .map(|index| resource_key(&format!("i-{index}")))
        .collect()
}

fn add_resource_section<'a>(
    builder: &mut ViewBuilder<'a>,
    id: &'static str,
    resources: &'a [ResourceKey],
) -> Result<(), Box<dyn Error>> {
    let count = u32::try_from(resources.len())?;
    let source: &'static [u8] = b"cur://aws/account-a/2026-12";
    let coverage = resources
        .iter()
        .map(|key| ResourceCoverageEvidence::new(key, Eligibility::Eligible, true, source))
        .collect::<Vec<_>>();
    let links = resources
        .iter()
        .map(|key| (key, source))
        .collect::<Vec<_>>();
    let no_findings: [&Finding; 0] = [];
    builder.add_section(SectionInput {
        id,
        status: SectionStatus::Complete,
        findings: &no_findings,
        eligible_resources: ResourceDenominator::Known {
            eligible: count,
            observed: count,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &coverage,
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links: &links,
        scope_explanations: &[],
        observed_at_ms: 1,
    })?;
    Ok(())
}

fn bounded_resource_view(resources: &[ResourceKey]) -> Result<AssessmentView<'_>, Box<dyn Error>> {
    let mut builder = ViewBuilder::new();
    let mut chunks = resources.chunks(MAX_PARQUET_BATCH_ROWS);
    if let Some(chunk) = chunks.next() {
        add_resource_section(&mut builder, "bounded", chunk)?;
    }
    if let Some(chunk) = chunks.next() {
        add_resource_section(&mut builder, "overflow", chunk)?;
    }
    Ok(builder.finish())
}

fn add_partial_scope_section<'a>(
    builder: &mut ViewBuilder<'a>,
    key: &'a ResourceKey,
    finding: &'a Finding,
    source: &'a [u8],
    scope: &'a ScopeKey,
) -> Result<(), Box<dyn Error>> {
    let coverage = [ResourceCoverageEvidence::new(
        key,
        Eligibility::Eligible,
        true,
        source,
    )];
    let links = [(key, source)];
    let findings = [finding];
    let outcomes = [ScopeOutcomeEvidence::new(
        scope,
        ScopeOutcome::Partial,
        source,
    )];
    let explanations = [ScopeExplanation::new(
        ScopeOutcome::Partial,
        scope,
        source,
        b"partial scope evidence",
    )];
    builder.add_section(SectionInput {
        id: "partial",
        status: SectionStatus::Partial,
        findings: &findings,
        eligible_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &coverage,
        expected_scopes: ScopeDenominator::Known { expected: 1 },
        scope_outcomes: &outcomes,
        source_links: &links,
        scope_explanations: &explanations,
        observed_at_ms: 1_735_689_600_002,
    })?;
    Ok(())
}

fn add_unavailable_scope_section<'a>(
    builder: &mut ViewBuilder<'a>,
    source: &'a [u8],
    scope: &'a ScopeKey,
    unknown_resource: &'a ResourceKey,
) -> Result<(), Box<dyn Error>> {
    let outcomes = [ScopeOutcomeEvidence::new(
        scope,
        ScopeOutcome::Inaccessible,
        source,
    )];
    let coverage = [ResourceCoverageEvidence::new(
        unknown_resource,
        Eligibility::Unknown,
        false,
        source,
    )];
    let links = [(unknown_resource, source)];
    let explanations = [ScopeExplanation::new(
        ScopeOutcome::Inaccessible,
        scope,
        source,
        b"access denied",
    )];
    builder.add_section(SectionInput {
        id: "unavailable",
        status: SectionStatus::Unavailable,
        findings: &[],
        eligible_resources: ResourceDenominator::Unknown,
        default_resources: ResourceDenominator::Unknown,
        resource_coverage: &coverage,
        expected_scopes: ScopeDenominator::Known { expected: 1 },
        scope_outcomes: &outcomes,
        source_links: &links,
        scope_explanations: &explanations,
        observed_at_ms: 1_735_689_600_003,
    })?;
    Ok(())
}

fn partial_and_unavailable_view<'a>(
    key: &'a ResourceKey,
    finding: &'a Finding,
    source: &'a [u8],
    scope: &'a ScopeKey,
    unavailable_scope: &'a ScopeKey,
    unknown_resource: &'a ResourceKey,
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let mut builder = ViewBuilder::new();
    add_partial_scope_section(&mut builder, key, finding, source, scope)?;
    add_unavailable_scope_section(&mut builder, source, unavailable_scope, unknown_resource)?;
    Ok(builder.finish())
}

#[test]
fn public_projection_accepts_exact_batch_limit_and_rejects_one_over() -> Result<(), Box<dyn Error>>
{
    let exact_keys = resource_keys(MAX_PARQUET_BATCH_ROWS)?;
    let exact_view = bounded_resource_view(&exact_keys)?;
    let exact_batch = project_private_rows(&exact_view)?;
    assert_eq!(exact_batch.resource_rows().len(), MAX_PARQUET_BATCH_ROWS);

    let oversized_keys = resource_keys(MAX_PARQUET_BATCH_ROWS + 1)?;
    let oversized_view = bounded_resource_view(&oversized_keys)?;
    assert!(matches!(
        project_private_rows(&oversized_view),
        Err(ParquetRowsError::Schema(SchemaError::BatchTooLarge {
            family: SchemaFamily::Resource,
            count,
            max,
        })) if count == MAX_PARQUET_BATCH_ROWS + 1 && max == MAX_PARQUET_BATCH_ROWS
    ));
    assert_eq!(exact_batch.resource_rows().len(), MAX_PARQUET_BATCH_ROWS);
    Ok(())
}

#[test]
fn partial_and_unavailable_coverage_survives_consumer_parquet_roundtrip()
-> Result<(), Box<dyn Error>> {
    let key = resource_key("i-partial")?;
    let source = b"cur://aws/account-a/2026-12";
    let finding = finding(source, b"i-partial")?;
    let partial_scope = scope_key(Some(&key), "DescribeInstancesPartial")?;
    let unavailable_scope = scope_key(None, "DescribeInstancesUnavailable")?;
    let unknown_resource = resource_key("i-unavailable")?;
    let view = partial_and_unavailable_view(
        &key,
        &finding,
        source,
        &partial_scope,
        &unavailable_scope,
        &unknown_resource,
    )?;
    let batch = project_private_rows(&view)?;
    let rows = parquet_coverage_rows(&batch)?;
    assert_partial_and_unavailable_coverage_rows(&rows)?;
    let partial = batch
        .coverage_rows()
        .iter()
        .find(|row| row.section_id() == "partial")
        .ok_or("missing partial row")?;
    assert_eq!(
        (
            partial.partial_scopes(),
            partial.unavailable_scopes(),
            partial.status()
        ),
        (1, 0, Some("partial"))
    );
    let unavailable_resource = batch
        .resource_rows()
        .iter()
        .find(|row| row.section_id() == "unavailable")
        .ok_or("missing unavailable resource row")?;
    assert_eq!(
        (
            unavailable_resource.eligibility(),
            unavailable_resource.observed()
        ),
        (None, false)
    );
    let unavailable = batch
        .coverage_rows()
        .iter()
        .find(|row| row.section_id() == "unavailable")
        .ok_or("missing unavailable row")?;
    assert_eq!(
        (
            unavailable.eligible_resources(),
            unavailable.observed_resources(),
            unavailable.unavailable_scopes(),
            unavailable.status()
        ),
        (None, None, 1, Some("unavailable"))
    );
    Ok(())
}
