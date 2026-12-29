#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use super::*;
#[test]
fn embedded_baseline_preserves_all_343_exact_operation_mappings() -> TestResult {
    let map = baseline_map()?;
    assert_eq!(map.operations().len(), 343);
    let actual = digest(
        map.operations()
            .iter()
            .filter(|row| {
                !NEW_SAFE_METADATA_OPERATIONS
                    .iter()
                    .any(|(service, operation, _)| {
                        row.service == *service && row.operation == *operation
                    })
            })
            .map(|row| format!("{}\t{}\t{}\n", row.service, row.operation, row.kind)),
    );
    assert_eq!(
        actual,
        "4cc158f1fa635ad960c71c38549bf2e865f82146cd024eecf6335404fe0f342c"
    );
    Ok(())
}

#[test]
fn embedded_baseline_preserves_191_canonical_cfn_kinds() -> TestResult {
    let map = baseline_map()?;
    assert_eq!(map.entries().len(), 191);
    assert!(map.entries().iter().all(
        |entry| matches!(&entry.target, KindTarget::Mapped { kind, .. } if kind == &entry.cfn_type)
    ));
    let actual = digest(
        map.entries()
            .iter()
            .filter(|row| !CENTRAL_ADDED_CFN_KINDS.contains(&row.cfn_type.as_str()))
            .filter_map(|row| match &row.target {
                KindTarget::Mapped { kind, .. } => {
                    Some(format!("{}\tmap\t{}\t-\n", row.cfn_type, kind))
                }
                KindTarget::Unmapped { .. } => None,
            }),
    );
    assert_eq!(
        actual,
        "79fac7e8c9c5f4f5ffbd862829aafe21c2c6ae07392b6378ff63ff8fb269194f"
    );
    Ok(())
}

#[test]
fn embedded_baseline_preserves_all_131_api_only_reasons() -> TestResult {
    let map = baseline_map()?;
    assert_eq!(map.api_only().len(), 131);
    let actual = digest(
        map.api_only()
            .iter()
            .filter(|row| !CENTRAL_ADDED_API_KINDS.contains(&row.kind.as_str()))
            .map(|row| format!("{}\tkind\t{}\n", row.kind, row.reason)),
    );
    assert_eq!(
        actual,
        "ca17681b5cab4b5ebfa4c8eb05fa830631d062857f95408d1bd70d2ad98d76ea"
    );
    Ok(())
}

#[test]
fn embedded_baseline_preserves_all_59_exact_scalar_relationships() -> TestResult {
    let map = baseline_map()?;
    assert_eq!(map.relations().len(), 60);
    let actual = digest(
        map.relations()
            .iter()
            .filter(|row| {
                matches!(row.source, ReviewedRelationSource::SelectedOutput(_))
                    && ![
                        "AWS::ApiOnly::IAMServiceSpecificCredential",
                        "AWS::Lambda::Version",
                        "AWS::Route53::KeySigningKey",
                    ]
                    .contains(&row.source_kind.as_str())
                    && !(row.source_kind == "AWS::EC2::Instance" && row.relation == "attached-to")
            })
            .map(scalar_relation_row)
            .collect::<Result<Vec<_>, _>>()?
            .into_iter(),
    );
    assert_eq!(
        actual,
        "d0c78c208512d77855273c227e2943230fdcd2439421f37e246a4dc99266564c"
    );
    Ok(())
}

#[test]
fn embedded_registry_accounts_for_every_pinned_cfn_type_without_duplicate_canonical_nodes()
-> TestResult {
    let map = embedded(include_bytes!(
        "../../../../../../catalog/cloudcontrol-universal.json"
    ))?;
    assert_eq!(map.entries().len(), 1_881);
    assert!(
        map.entries()
            .windows(2)
            .all(|pair| matches!(pair, [left, right] if left.cfn_type < right.cfn_type))
    );
    assert!(map.operations().windows(2).all(|pair| matches!(pair, [left, right] if (&left.service, &left.operation) < (&right.service, &right.operation))));
    Ok(())
}
