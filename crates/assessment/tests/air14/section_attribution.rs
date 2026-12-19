use super::*;

#[test]
fn duplicate_resource_findings_keep_section_attribution_in_parquet() -> Result<(), Box<dyn Error>> {
    let key = resource_key("i-0abc1234")?;
    let source: &[u8] = b"cur://aws/account-a/2026-12";
    let finding = finding(source, b"i-0abc1234")?;
    let findings = [&finding];
    let coverage = [ResourceCoverageEvidence::new(
        &key,
        Eligibility::Eligible,
        true,
        source,
    )];
    let links = [(&key, source)];
    let mut builder = ViewBuilder::new();
    for id in ["section-a", "section-b"] {
        builder.add_section(SectionInput {
            id,
            status: SectionStatus::Complete,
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
            expected_scopes: ScopeDenominator::Known { expected: 0 },
            scope_outcomes: &[],
            source_links: &links,
            scope_explanations: &[],
            observed_at_ms: 1_735_689_600_000,
        })?;
    }
    let view = builder.finish();
    let metadata = [
        ParquetResourceMetadata::new(
            &key,
            ResourceIdentityMetadata::new(
                Some("123456789012"),
                Some("us-east-1"),
                Some("AWS::EC2::Instance"),
                Some("i-0abc1234"),
            ),
            ResourceLifecycleMetadata::new(None, None, None, None),
        ),
        ParquetResourceMetadata::new(
            &key,
            ResourceIdentityMetadata::new(
                Some("123456789012"),
                Some("us-east-1"),
                Some("AWS::EC2::Instance"),
                Some("i-0abc1234"),
            ),
            ResourceLifecycleMetadata::new(None, None, None, None),
        ),
    ];
    let batch = project_rows_for_audience_with_resource_metadata(
        &view,
        &metadata,
        ParquetRowsAudience::Private,
    )?;
    assert_eq!(
        batch
            .finding_rows()
            .iter()
            .map(|row| row.section_id())
            .collect::<Vec<_>>(),
        ["section-a", "section-b"]
    );
    let rows = parquet_finding_rows(&batch)?;
    assert_parquet_finding_rows(&rows, &batch)?;
    assert_eq!(rows.len(), 2);
    Ok(())
}
