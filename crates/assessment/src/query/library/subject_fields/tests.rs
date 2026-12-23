#![allow(
    clippy::panic_in_result_fn,
    reason = "test assertions in fallible tests"
)]

use super::*;
use crate::query::library::{
    InventoryLibrary, Question, inventory_snapshot_schema,
    projection::{
        CapturedCoverage, CapturedDetail, CapturedInventory, CapturedProjection, CapturedResource,
        CapturedScope, DetailMissingReason,
    },
};
use crate::query::q03::{QueryBudget, QueryOutcome, Scalar};
use inventory_core::{
    inventory::{AccountId, Region, ResourceId, ResourceKey},
    record::{KeyRef, Record, RecordBuilder, ValueRef},
};
use inventory_read::native::NativeReadContract;
use tokio_util::sync::CancellationToken;

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn catalog() -> TestResult<RuntimeCatalog<'static>> {
    Ok(RuntimeCatalog::from_bytes(include_bytes!(
        "../../../../../../catalog/aws-api.catalog"
    ))?)
}

fn ids(values: &[u32]) -> TestResult<Vec<FieldId>> {
    Ok(values
        .iter()
        .map(|value| FieldId::new(*value))
        .collect::<Result<_, _>>()?)
}

/// The field path each `tests/ailibNN.rs` pack builds, by its catalog id.
fn pinned(subject: Subject, catalog: &RuntimeCatalog<'_>) -> TestResult<SubjectFieldPath> {
    Ok(match subject {
        Subject::Instances => SubjectFieldPath::new(subject, ids(&[26_130, 17_136])?),
        Subject::Volumes
        | Subject::Snapshots
        | Subject::Vpcs
        | Subject::Subnets
        | Subject::NatGateways
        | Subject::Functions
        | Subject::Endpoints => SubjectFieldPath::new(subject, ids(&[26_130])?),
        Subject::Addresses => {
            SubjectFieldPath::eip_association(ids(&[1_848])?, ids(&[13_214])?, ids(&[17_307])?)
        }
        Subject::LoadBalancers => SubjectFieldPath::new(subject, ids(&[26_130, 4_497])?),
        Subject::Databases => SubjectFieldPath::new(subject, ids(&[6_442])?),
        Subject::Clusters | Subject::Containers => {
            SubjectFieldPath::new(subject, path(catalog, &["status"])?)
        }
        Subject::Certificates => SubjectFieldPath::new(subject, ids(&[26_218])?),
        Subject::Buckets => SubjectFieldPath::new(subject, ids(&[3_222])?),
        // Read by name from the map, not the pack tests' stand-in field.
        Subject::Queues => SubjectFieldPath::queue_fifo_attribute(ids(&[2_003])?),
        Subject::Topics => SubjectFieldPath::topic_fifo_attribute(ids(&[2_003])?),
        Subject::LogGroups => SubjectFieldPath::new(subject, ids(&[40_163])?),
        Subject::Backups => SubjectFieldPath::new(subject, ids(&[29_687])?),
        Subject::Stacks => SubjectFieldPath::new(subject, ids(&[25_956])?),
    })
}

fn contract() -> NativeReadContract {
    NativeReadContract {
        endpoint_host: "fixture".to_owned(),
        endpoint_port: 5432,
        catalog_digest: [1; 32],
        database_name: "inventory".to_owned(),
        database_oid: 1,
        collation: "C".to_owned(),
        collation_version: None,
        collation_provider: "libc".to_owned(),
        locale: Some("C".to_owned()),
        actual_collation_version: None,
    }
}

#[test]
fn every_subject_resolves_to_the_path_its_pack_tests_pin() -> TestResult {
    let catalog = catalog()?;
    let registrations = subject_fields(&catalog)?;
    assert_eq!(registrations.len(), Subject::ALL.len());
    for (subject, registration) in Subject::ALL.into_iter().zip(&registrations) {
        assert_eq!(
            registration.field,
            pinned(subject, &catalog)?,
            "{subject:?}"
        );
        assert_eq!(registration.field.subject(), subject);
        assert_eq!(registration.schema.kind().as_str(), subject.catalog_kind());
        assert_eq!(
            subject_registration(&catalog, subject)?,
            registration.clone()
        );
    }
    Ok(())
}

#[test]
fn every_registration_is_accepted_by_the_capture_and_projects_its_subject() -> TestResult {
    let catalog = catalog()?;
    for registration in subject_fields(&catalog)? {
        let subject = registration.field.subject();
        let capture = CapturedInventory::new(
            contract(),
            vec![registration.schema.clone()],
            vec![registration.field.clone()],
            Vec::new(),
            Vec::new(),
        )?;
        let projection = CapturedProjection::project(&capture, subject)?;
        assert!(projection.coverage().scopes().is_empty());
    }
    Ok(())
}

#[test]
fn a_named_map_entry_must_be_read_from_attributes() -> TestResult {
    let catalog = catalog()?;
    let queues = subject_registration(&catalog, Subject::Queues)?;
    let capture = |field: SubjectFieldPath| {
        CapturedInventory::new(
            contract(),
            vec![queues.schema.clone()],
            vec![field],
            Vec::new(),
            Vec::new(),
        )
    };
    assert!(capture(queues.field.clone()).is_ok());
    // The queue's schema types `Attributes` only, so another map path is
    // refused before its column could be looked up.
    assert_eq!(
        capture(SubjectFieldPath::queue_fifo_attribute(ids(&[26_130])?)).err(),
        Some(ProjectionError::InvalidSubjectField)
    );
    Ok(())
}

#[test]
fn a_catalog_name_that_is_missing_refuses_unsupported_schema() -> TestResult {
    let catalog = catalog()?;
    assert_eq!(
        path(&catalog, &["State", "NoSuchFieldNameInTheCatalog"]),
        Err(ProjectionError::UnsupportedSchema)
    );
    assert_eq!(path(&catalog, &["State"])?, ids(&[26_130])?);
    let status = catalog
        .catalog()
        .field_id("status")
        .ok()
        .flatten()
        .ok_or(ProjectionError::UnsupportedSchema)?;
    assert_eq!(path(&catalog, &["status"])?, vec![status]);
    assert_eq!(path(&catalog, &[])?, Vec::new());
    Ok(())
}

fn record(build: impl FnOnce(&mut RecordBuilder) -> TestResult) -> TestResult<Record> {
    let mut builder = RecordBuilder::new(1024, 16, 4)?;
    builder.begin_map(None)?;
    build(&mut builder)?;
    builder.end()?;
    Ok(builder.finish()?)
}

async fn state_rows(
    registration: &SubjectRegistration,
    record: Record,
) -> TestResult<Vec<Vec<Scalar>>> {
    state_rows_with(
        registration,
        record,
        CapturedDetail::Missing(DetailMissingReason::NotCaptured),
    )
    .await
}

async fn state_rows_with(
    registration: &SubjectRegistration,
    record: Record,
    detail: CapturedDetail,
) -> TestResult<Vec<Vec<Scalar>>> {
    let subject = registration.field.subject();
    let account = AccountId::parse("111111111111")?;
    let region = Region::parse("us-east-1")?;
    let kind = Kind::parse(subject.catalog_kind())?;
    let capture = CapturedInventory::new(
        contract(),
        vec![registration.schema.clone()],
        vec![registration.field.clone()],
        vec![CapturedScope::new(
            account.clone(),
            region.clone(),
            kind.clone(),
            CapturedCoverage::Complete,
        )],
        vec![CapturedResource::new(
            ResourceKey {
                account,
                region,
                kind,
                id: ResourceId::parse("r-1")?,
            },
            record,
            detail,
        )],
    )?;
    let (tables, coverage) = CapturedProjection::project(&capture, subject)?.into_parts();
    let schema = inventory_snapshot_schema()?;
    let library = InventoryLibrary::new(&schema)?;
    match library
        .run(
            subject,
            Question::ByState,
            &tables,
            &coverage,
            None,
            None,
            QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await?
    {
        QueryOutcome::Complete { rows, .. } => Ok(rows.into_iter().map(|row| row.0).collect()),
        other => Err(format!("unexpected outcome {other:?}").into()),
    }
}

#[tokio::test]
async fn registered_paths_read_the_state_the_pack_tests_expect() -> TestResult {
    let catalog = catalog()?;
    let text = |value: &str| Scalar::Text(value.into());
    let row = |state: &str| {
        vec![
            text("111111111111"),
            text("us-east-1"),
            text(state),
            Scalar::Integer(1),
        ]
    };

    let instances = subject_registration(&catalog, Subject::Instances)?;
    let [state, name] = ids(&[26_130, 17_136])?[..] else {
        return Err("path".into());
    };
    let running = record(|builder| {
        builder.begin_map(Some(KeyRef::Field(state)))?;
        builder.scalar(Some(KeyRef::Field(name)), ValueRef::Text("running"))?;
        builder.end()?;
        Ok(())
    })?;
    assert_eq!(state_rows(&instances, running).await?, vec![row("running")]);

    for (subject, status) in [
        (Subject::Clusters, "ACTIVE"),
        (Subject::Containers, "RUNNING"),
    ] {
        let registration = subject_registration(&catalog, subject)?;
        let [status_field] = registration.field.path() else {
            return Err("cluster status path is not direct".into());
        };
        let expected = catalog
            .catalog()
            .field_id("status")
            .ok()
            .flatten()
            .ok_or(ProjectionError::UnsupportedSchema)?;
        assert_eq!(*status_field, expected);
        let cluster = record(|builder| {
            builder.scalar(Some(KeyRef::Field(*status_field)), ValueRef::Text(status))?;
            Ok(())
        })?;
        assert_eq!(state_rows(&registration, cluster).await?, vec![row(status)]);
    }

    // SQS `Attributes` is a string map: the sweep stores its entries under
    // name keys (`Key::Name("FifoQueue")`), never as catalog fields.
    let queues = subject_registration(&catalog, Subject::Queues)?;
    let attributes = FieldId::new(2_003)?;
    let queue = |value: &str| {
        record(|builder| {
            builder.begin_map(Some(KeyRef::Field(attributes)))?;
            builder.scalar(Some(KeyRef::Name("FifoQueue")), ValueRef::Text(value))?;
            builder.end()?;
            Ok(())
        })
    };
    assert_eq!(
        state_rows(&queues, queue("true")?).await?,
        vec![row("fifo")]
    );
    assert_eq!(
        state_rows(&queues, queue("false")?).await?,
        vec![row("standard")]
    );
    // Without detail evidence an absent attribute is not observed.
    let bare = record(|builder| {
        builder.begin_map(Some(KeyRef::Field(attributes)))?;
        builder.end()?;
        Ok(())
    })?;
    assert_eq!(
        state_rows(&queues, bare.clone()).await?,
        Vec::<Vec<Scalar>>::new()
    );
    // Even with complete detail a queue needs the attribute (the pack's
    // queue rule); an SNS topic without `FifoTopic` is an observed absent
    // value (the pack's topic rule).
    assert_eq!(
        state_rows_with(&queues, bare.clone(), CapturedDetail::Complete).await?,
        Vec::<Vec<Scalar>>::new()
    );
    let topics = subject_registration(&catalog, Subject::Topics)?;
    assert_eq!(
        state_rows_with(&topics, bare, CapturedDetail::Complete).await?,
        vec![vec![
            text("111111111111"),
            text("us-east-1"),
            Scalar::Null,
            Scalar::Integer(1)
        ]]
    );

    let stacks = subject_registration(&catalog, Subject::Stacks)?;
    let status = FieldId::new(25_956)?;
    let created = record(|builder| {
        builder.scalar(
            Some(KeyRef::Field(status)),
            ValueRef::Text("CREATE_COMPLETE"),
        )?;
        Ok(())
    })?;
    assert_eq!(
        state_rows(&stacks, created).await?,
        vec![row("CREATE_COMPLETE")]
    );
    // A record without the field has no observed state, so no group.
    let empty = record(|_| Ok(()))?;
    assert_eq!(state_rows(&stacks, empty).await?, Vec::<Vec<Scalar>>::new());
    Ok(())
}
