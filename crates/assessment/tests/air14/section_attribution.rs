use super::*;
use inventory_assessment::report::parquet::{
    Column, PARQUET_SCHEMA_V1, PARQUET_SCHEMA_V2, prepare_report_for_version,
    prepare_report_with_resource_metadata_for_version, project_rows_for_audience_for_version,
    project_rows_for_audience_with_resource_metadata_for_version, project_view_for_version,
    project_view_with_resource_metadata_for_version,
};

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
    let v1 = project_rows_for_audience_with_resource_metadata(
        &view,
        &metadata,
        ParquetRowsAudience::Private,
    )?;
    assert_eq!(v1.schema_version(), ParquetSchemaVersion::V1);
    assert_eq!(v1.schema(SchemaFamily::Finding).columns().len(), 19);
    let v1_rows = parquet_finding_rows(&v1)?;
    assert_parquet_finding_rows(&v1_rows, &v1)?;
    assert_eq!(v1_rows.len(), 2);
    assert!(v1_rows.iter().all(|row| row.len() == 19));

    let v2 = project_rows_for_audience_with_resource_metadata_for_version(
        &view,
        &metadata,
        ParquetRowsAudience::Private,
        ParquetSchemaVersion::V2,
    )?;
    assert_eq!(
        v2.finding_rows()
            .iter()
            .map(|row| row.section_id())
            .collect::<Vec<_>>(),
        ["section-a", "section-b"]
    );

    let v2_rows = parquet_finding_rows(&v2)?;
    assert_parquet_finding_rows(&v2_rows, &v2)?;
    let [first, second] = v2_rows.as_slice() else {
        return Err("expected two V2 findings".into());
    };
    assert_eq!(first.len(), 20);
    assert_eq!(second.len(), 20);
    assert_eq!(first.get_bytes(7)?.data(), second.get_bytes(7)?.data());
    let [v1_first, v1_second] = v1_rows.as_slice() else {
        return Err("expected two V1 findings".into());
    };
    assert_eq!(first.get_bytes(7)?.data(), v1_first.get_bytes(7)?.data());
    assert_eq!(second.get_bytes(7)?.data(), v1_second.get_bytes(7)?.data());
    assert_eq!(first.get_string(19)?, "section-a");
    assert_eq!(second.get_string(19)?, "section-b");

    let version = ParquetSchemaVersion::V2;
    let columns = v2.schema(SchemaFamily::Finding).columns();
    assert_eq!(
        columns.get(..19),
        Some(v1.schema(SchemaFamily::Finding).columns())
    );
    assert_eq!(
        columns.last(),
        Some(&Column::new(
            "finding.section_id",
            ColumnType::Utf8,
            false,
            false
        ))
    );
    assert!(PARQUET_SCHEMA_V1.validate().is_ok());
    assert!(PARQUET_SCHEMA_V2.validate().is_ok());
    let borrowed = project_view_for_version(&view, version)?;
    let borrowed_metadata =
        project_view_with_resource_metadata_for_version(&view, &metadata, version)?;
    let materialized =
        project_rows_for_audience_for_version(&view, ParquetRowsAudience::Private, version)?;
    let plan = prepare_report_for_version(&view, version)?;
    let plan_metadata =
        prepare_report_with_resource_metadata_for_version(&view, &metadata, version)?;
    for family in [
        SchemaFamily::Resource,
        SchemaFamily::Finding,
        SchemaFamily::FindingSummary,
        SchemaFamily::Coverage,
    ] {
        let expected = PARQUET_SCHEMA_V2.schema(family);
        assert_eq!(expected.version(), version);
        assert_eq!(v2.schema(family), expected);
        assert_eq!(borrowed.schema(family), expected);
        assert_eq!(borrowed_metadata.schema(family), expected);
        assert_eq!(materialized.schema(family), expected);
        assert_eq!(plan.schema(family), expected);
        assert_eq!(plan_metadata.schema(family), expected);
        assert_eq!(v1.schema(family), PARQUET_SCHEMA_V1.schema(family));
    }
    assert_eq!(v2.schema_version(), version);
    assert_eq!(borrowed.schema_version(), version);
    assert_eq!(borrowed_metadata.schema_version(), version);
    assert_eq!(materialized.schema_version(), version);
    for current_plan in [&plan, &plan_metadata] {
        assert_eq!(current_plan.schema_version(), version);
        let finding_statistics = current_plan.statistics(SchemaFamily::Finding);
        assert_eq!(finding_statistics.row_count(), 2);
        let section = finding_statistics
            .columns()
            .iter()
            .find(|column| column.column() == "finding.section_id")
            .ok_or("missing section statistics")?;
        assert_eq!((section.known_rows(), section.null_rows()), (2, 0));
    }

    let v1_plan = prepare_report_for_version(&view, ParquetSchemaVersion::V1)?;
    assert_eq!(v1_plan.schema_version(), ParquetSchemaVersion::V1);
    assert_eq!(
        v1_plan.schema(SchemaFamily::Finding),
        PARQUET_SCHEMA_V1.schema(SchemaFamily::Finding)
    );
    assert_eq!(
        v1_plan.statistics(SchemaFamily::Finding).columns().len(),
        19
    );

    for current_version in [ParquetSchemaVersion::V1, ParquetSchemaVersion::V2] {
        assert!(matches!(
            project_rows_for_audience_for_version(
                &view,
                ParquetRowsAudience::ShareSafe,
                current_version
            ),
            Err(ParquetRowsError::ShareProjectionUnavailable)
        ));
        assert!(matches!(
            project_rows_for_audience_with_resource_metadata_for_version(
                &view,
                &metadata,
                ParquetRowsAudience::ShareSafe,
                current_version
            ),
            Err(ParquetRowsError::ShareProjectionUnavailable)
        ));
    }
    Ok(())
}

#[test]
fn explicit_v2_empty_report_retains_version_and_families() -> Result<(), Box<dyn Error>> {
    let view = ViewBuilder::new().finish();
    let version = ParquetSchemaVersion::V2;
    let batch =
        project_rows_for_audience_for_version(&view, ParquetRowsAudience::Private, version)?;
    let plan = prepare_report_for_version(&view, version)?;
    assert_eq!(batch.schema_version(), version);
    assert_eq!(plan.schema_version(), version);
    for family in [
        SchemaFamily::Resource,
        SchemaFamily::Finding,
        SchemaFamily::FindingSummary,
        SchemaFamily::Coverage,
    ] {
        let expected = PARQUET_SCHEMA_V2.schema(family);
        assert_eq!(batch.schema(family), expected);
        assert_eq!(plan.schema(family), expected);
        let statistics = plan.statistics(family);
        assert_eq!(statistics.row_count(), 0);
        assert_eq!(statistics.columns().len(), expected.columns().len());
    }
    assert!(batch.resource_rows().is_empty());
    assert!(batch.finding_rows().is_empty());
    assert!(batch.finding_summaries().is_empty());
    assert!(batch.coverage_rows().is_empty());
    Ok(())
}
