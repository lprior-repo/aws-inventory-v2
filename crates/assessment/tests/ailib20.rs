use inventory_assessment::query::{
    library::{
        self, InventoryLibrary, Question, ailib20,
        projection::{
            CapturedDetail, CapturedResource, DetailMissingReason, Subject, SubjectFieldPath,
        },
    },
    q03::{EvalRow, QueryBudget, QueryOutcome, Scalar},
};
use inventory_core::{
    catalog::runtime::RuntimeCatalog,
    inventory::{
        AccountId, Column, Kind, KindSchema, Region, ResourceId, ResourceKey, ScalarType, SqlName,
    },
    record::{FieldId, KeyRef, Record, RecordBuilder, ValueRef},
};
use std::{error::Error, sync::Arc};
use tokio_util::sync::CancellationToken;

#[path = "../test_support/inventory_questions.rs"]
mod inventory_questions;

use inventory_questions::CapturedQuestionFixture;

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

const ACCOUNT_A: &str = "111111111111";
const ACCOUNT_B: &str = "222222222222";
const EAST: &str = "us-east-1";
const WEST: &str = "us-west-2";
const KIND: &str = "AWS::CloudFormation::Stack";
const STACK_STATUS_FIELD: u32 = 25_956;

fn native_schema() -> TestResult<(Arc<KindSchema>, Vec<FieldId>)> {
    let catalog = RuntimeCatalog::from_bytes(include_bytes!("../../../catalog/aws-api.catalog"))?;
    let field = FieldId::new(STACK_STATUS_FIELD)?;
    if catalog.catalog().field_name(field).ok() != Some(ailib20::STATE_FIELD_NAME) {
        return Err(std::io::Error::other("catalog field id is not StackStatus").into());
    }
    let schema = Arc::new(KindSchema::new(
        Kind::parse(KIND)?,
        SqlName::parse("stack")?,
        vec![Column::new(vec![field], ScalarType::Text)?],
    )?);
    Ok((schema, vec![field]))
}

fn stack(
    account: &str,
    region: &str,
    id: &str,
    status: Option<&str>,
    kind: &Kind,
    path: &[FieldId],
    detail: CapturedDetail,
) -> TestResult<CapturedResource> {
    let field = path
        .first()
        .ok_or_else(|| std::io::Error::other("empty StackStatus path"))?;
    let mut builder = RecordBuilder::new(1024, 8, 2)?;
    builder.begin_map(None)?;
    if let Some(status) = status {
        builder.scalar(Some(KeyRef::Field(*field)), ValueRef::Text(status))?;
    }
    builder.end()?;
    let record: Record = builder.finish()?;
    let key = ResourceKey {
        account: AccountId::parse(account)?,
        region: Region::parse(region)?,
        kind: kind.clone(),
        id: ResourceId::parse(id)?,
    };
    Ok(CapturedResource::new(key, record, detail))
}

fn text(value: &str) -> Scalar {
    Scalar::Text(value.into())
}

#[tokio::test]
async fn by_state_keeps_raw_status_and_groups_complete_absent_status_but_not_unavailable()
-> TestResult {
    let (schema, path) = native_schema()?;
    let kind = schema.kind();
    let rows = vec![
        stack(
            ACCOUNT_A,
            EAST,
            "stack-a1",
            Some("CREATE_COMPLETE"),
            kind,
            &path,
            CapturedDetail::Complete,
        )?,
        stack(
            ACCOUNT_A,
            WEST,
            "stack-a2",
            None,
            kind,
            &path,
            CapturedDetail::Complete,
        )?,
        stack(
            ACCOUNT_B,
            EAST,
            "stack-b1",
            Some("FUTURE_STATUS_9"),
            kind,
            &path,
            CapturedDetail::Complete,
        )?,
        stack(
            ACCOUNT_B,
            WEST,
            "stack-b2",
            None,
            kind,
            &path,
            CapturedDetail::Missing(DetailMissingReason::NotCaptured),
        )?,
    ];
    let fixture = CapturedQuestionFixture::two_account(
        Subject::Stacks,
        vec![Arc::clone(&schema)],
        vec![SubjectFieldPath::new(Subject::Stacks, path)],
        rows,
        0xA11B_2020,
    )?;
    let (tables, coverage) = fixture.project(Subject::Stacks)?.into_parts();
    let snapshot_schema = library::inventory_snapshot_schema()?;
    let pack = ailib20::new(&snapshot_schema)?;
    let library = InventoryLibrary::new(&snapshot_schema)?;
    let expected = vec![
        EvalRow(vec![
            text(ACCOUNT_A),
            text(EAST),
            text("CREATE_COMPLETE"),
            Scalar::Integer(1),
        ]),
        EvalRow(vec![
            text(ACCOUNT_A),
            text(WEST),
            Scalar::Null,
            Scalar::Integer(1),
        ]),
        EvalRow(vec![
            text(ACCOUNT_B),
            text(EAST),
            text("FUTURE_STATUS_9"),
            Scalar::Integer(1),
        ]),
    ];
    let direct = pack
        .run(
            Question::ByState,
            &tables,
            &coverage,
            None,
            None,
            QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await?;
    let consumed = library
        .run(
            Subject::Stacks,
            Question::ByState,
            &tables,
            &coverage,
            None,
            None,
            QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await?;
    for outcome in [direct, consumed] {
        match outcome {
            QueryOutcome::Complete { rows, .. } => assert_eq!(rows, expected),
            other => {
                return Err(std::io::Error::other(format!(
                    "expected complete result, received {other:?}"
                ))
                .into());
            }
        }
    }
    Ok(())
}
