use inventory_assessment::query::library::{
    InventoryLibrary, Question, ailib17,
    projection::{
        CapturedDetail, CapturedInventory, CapturedProjection, DetailMissingReason,
        ProjectionError, Subject,
    },
};
use proptest::prelude::*;

#[path = "../test_support/inventory_questions.rs"]
mod inventory_questions;
#[path = "ailib17/support.rs"]
mod support;

use support::*;

#[tokio::test]
async fn all_five_backup_vault_questions_match_independent_native_fixture_answers() -> TestResult {
    let schema = snapshot_schema()?;
    let fixture = fixture()?;
    let (tables, coverage) = fixture.project(Subject::Backups)?.into_parts();
    let direct = ailib17::new(&schema)?;
    let registered = ailib17::register(&schema)?;
    let library = InventoryLibrary::new(&schema)?;
    let consumer = library
        .pack(Subject::Backups)
        .ok_or_else(|| std::io::Error::other("backup-vault pack not registered"))?;
    assert_state_projection(&tables)?;
    assert_registration(&direct)?;
    assert_registration(consumer)?;
    assert_eq!(registered.definitions().len(), Question::ALL.len());
    assert_all_fixture_rows(&direct, &library, &tables, &coverage).await?;
    Ok(())
}

#[tokio::test]
async fn missing_backup_scope_is_unknown_without_zero_or_cross_account_results_then_recovers()
-> TestResult {
    let schema = snapshot_schema()?;
    let fixture = fixture()?;
    let direct = ailib17::new(&schema)?;
    let library = InventoryLibrary::new(&schema)?;
    let baseline = fixture.project(Subject::Backups)?.into_parts();
    assert_all_fixture_rows(&direct, &library, &baseline.0, &baseline.1).await?;

    let adverse = fixture
        .without_coverage(ACCOUNT_A)?
        .project(Subject::Backups)?
        .into_parts();
    assert_rejected(&direct, &library, &adverse.0, &adverse.1, None, None).await?;
    for (account, region) in [
        (Some(ACCOUNT_A), None),
        (Some(ACCOUNT_A), Some(EAST)),
        (Some(ACCOUNT_A), Some(WEST)),
    ] {
        assert_rejected(&direct, &library, &adverse.0, &adverse.1, account, region).await?;
    }
    assert_rejected(
        &direct,
        &library,
        &baseline.0,
        &baseline.1,
        Some(ACCOUNT_A),
        Some(WEST),
    )
    .await?;

    let scoped_adverse = fixture
        .without_coverage_at(ACCOUNT_A, EAST)?
        .project(Subject::Backups)?
        .into_parts();
    assert_rejected(
        &direct,
        &library,
        &scoped_adverse.0,
        &scoped_adverse.1,
        Some(ACCOUNT_A),
        Some(EAST),
    )
    .await?;
    assert_scope_rows(
        &direct,
        &library,
        &scoped_adverse.0,
        &scoped_adverse.1,
        ACCOUNT_B,
        WEST,
    )
    .await?;
    assert_degraded_coverage_rejected(&fixture, &direct, &library).await?;

    let recovered = fixture.recovered().project(Subject::Backups)?.into_parts();
    assert_all_fixture_rows(&direct, &library, &recovered.0, &recovered.1).await?;
    Ok(())
}

#[tokio::test]
async fn account_b_scope_answers_match_expected_scope_rows_without_cross_account_leak() -> TestResult
{
    let schema = snapshot_schema()?;
    let fixture = fixture()?;
    let direct = ailib17::new(&schema)?;
    let library = InventoryLibrary::new(&schema)?;
    let (tables, coverage) = fixture.project(Subject::Backups)?.into_parts();
    for question in Question::ALL {
        let rows = expected_scope(question, ACCOUNT_B, WEST);
        assert_rows(
            run_consumer(
                &library,
                question,
                &tables,
                &coverage,
                Some(ACCOUNT_B),
                Some(WEST),
            )
            .await?,
            question,
            rows.clone(),
        )?;
        assert_rows(
            run_pack(
                &direct,
                question,
                &tables,
                &coverage,
                Some(ACCOUNT_B),
                Some(WEST),
            )
            .await?,
            question,
            rows,
        )?;
    }
    Ok(())
}

#[tokio::test]
async fn conflicting_backup_identity_is_rejected_for_different_record_and_detail() -> TestResult {
    let fixture = fixture()?;
    let (schema, type_path) = native_schema()?;
    let duplicate = resource(
        ACCOUNT_A,
        EAST,
        VAULT_A_STANDARD,
        Some("LOGICALLY_AIR_GAPPED_BACKUP_VAULT"),
        schema.kind(),
        &type_path,
        CapturedDetail::Missing(DetailMissingReason::Truncated),
    )?;
    let mut resources = fixture.capture().resources().to_vec();
    resources.push(duplicate);
    let capture = CapturedInventory::new(
        fixture.capture().contract().clone(),
        fixture.capture().schemas().to_vec(),
        fixture.capture().subject_fields().to_vec(),
        fixture.capture().scopes().to_vec(),
        resources,
    )?;
    match CapturedProjection::project(&capture, Subject::Backups) {
        Err(ProjectionError::ConflictingIdentity) => Ok(()),
        Err(error) => Err(std::io::Error::other(format!(
            "expected conflicting identity, received {error:?}"
        ))
        .into()),
        Ok(_) => Err(std::io::Error::other("conflicting backup identity was accepted").into()),
    }
}

#[tokio::test]
async fn complete_backup_without_vault_type_is_excluded_from_state_groups() -> TestResult {
    let (tables, coverage) = unclassified_fixture_parts()?;
    let schema = snapshot_schema()?;
    let direct = ailib17::new(&schema)?;
    assert_rows(
        run_pack(&direct, Question::ByState, &tables, &coverage, None, None).await?,
        Question::ByState,
        vec![
            row(vec![
                text(ACCOUNT_A),
                text(EAST),
                text("BACKUP_VAULT"),
                integer(1),
            ]),
            row(vec![
                text(ACCOUNT_B),
                text(WEST),
                text("LOGICALLY_AIR_GAPPED_BACKUP_VAULT"),
                integer(1),
            ]),
        ],
    )
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 8,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xA11B_1717),
        ..ProptestConfig::default()
    })]

    #[test]
    fn seeded_backup_reorder_and_identity_repeat_preserve_all_five_answers(seed in 0u64..=u64::MAX) {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build()
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        runtime.block_on(async {
            let schema = snapshot_schema().map_err(|error| TestCaseError::fail(error.to_string()))?;
            let fixture = fixture().map_err(|error| TestCaseError::fail(error.to_string()))?;
            let variant = fixture.permuted(seed, true).map_err(|error| TestCaseError::fail(error.to_string()))?;
            let baseline = fixture.project(Subject::Backups).map_err(|error| TestCaseError::fail(error.to_string()))?.into_parts();
            let permuted = variant.project(Subject::Backups).map_err(|error| TestCaseError::fail(error.to_string()))?.into_parts();
            let direct = ailib17::new(&schema).map_err(|error| TestCaseError::fail(error.to_string()))?;
            let library = InventoryLibrary::new(&schema).map_err(|error| TestCaseError::fail(error.to_string()))?;
            for question in Question::ALL {
                let rows = expected(question);
                let before = run_pack(&direct, question, &baseline.0, &baseline.1, None, None).await
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
                let after = run_pack(&direct, question, &permuted.0, &permuted.1, None, None).await
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
                let consumer_before = run_consumer(&library, question, &baseline.0, &baseline.1, None, None).await
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
                let consumer_after = run_consumer(&library, question, &permuted.0, &permuted.1, None, None).await
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
                assert_rows(before, question, rows.clone()).map_err(|error| TestCaseError::fail(error.to_string()))?;
                assert_rows(after, question, rows.clone()).map_err(|error| TestCaseError::fail(error.to_string()))?;
                assert_rows(consumer_before, question, rows.clone()).map_err(|error| TestCaseError::fail(error.to_string()))?;
                assert_rows(consumer_after, question, rows).map_err(|error| TestCaseError::fail(error.to_string()))?;
            }
                    Ok::<(), TestCaseError>(())
        })?;
    }
}
