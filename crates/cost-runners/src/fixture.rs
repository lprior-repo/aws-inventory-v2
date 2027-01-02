use inventory_assessment::query::library::Subject;
use inventory_assessment::query::library::projection::{
    CapturedCoverage, CapturedDetail, CapturedInventory, CapturedResource, CapturedScope,
    DetailMissingReason, SubjectFieldPath,
};
use inventory_core::inventory::{
    AccountId, Kind, KindSchema, Region, ResourceId, ResourceKey, SqlName,
};
use inventory_core::record::{FieldId, KeyRef, RecordBuilder, ValueRef};
use inventory_read::native::NativeReadContract;
use std::sync::Arc;

pub type FixtureResult<T> = Result<T, Box<dyn std::error::Error>>;

#[must_use]
pub fn fixture_contract() -> NativeReadContract {
    NativeReadContract {
        endpoint_host: String::from("fixture"),
        endpoint_port: 5432,
        catalog_digest: [1; 32],
        database_name: String::from("inventory"),
        database_oid: 1,
        collation: String::from("C"),
        collation_version: None,
        collation_provider: String::from("libc"),
        locale: Some(String::from("C")),
        actual_collation_version: None,
    }
}

fn state_path() -> FixtureResult<[FieldId; 2]> {
    Ok([FieldId::new(26_130)?, FieldId::new(17_136)?])
}

fn kind_schema(subject: Subject) -> FixtureResult<Arc<KindSchema>> {
    let kind = Kind::parse(subject.catalog_kind())?;
    Ok(Arc::new(KindSchema::new(
        kind,
        SqlName::parse(&format!("ailib{:02}", subject.pack_number()))?,
        vec![inventory_core::inventory::Column::new(
            state_path()?.into(),
            inventory_core::inventory::ScalarType::Text,
        )?],
    )?))
}

fn subject_field(subject: Subject) -> FixtureResult<SubjectFieldPath> {
    Ok(SubjectFieldPath::new(subject, state_path()?.into()))
}

fn resource(
    subject: Subject,
    account: &str,
    region: &str,
    id: &str,
    state: &str,
    complete: bool,
) -> FixtureResult<CapturedResource> {
    let key = ResourceKey {
        account: AccountId::parse(account)?,
        region: Region::parse(region)?,
        kind: Kind::parse(subject.catalog_kind())?,
        id: ResourceId::parse(id)?,
    };
    let mut builder = RecordBuilder::new(1024, 16, 4)?;
    builder.begin_map(None)?;
    let path = state_path()?;
    let first = path
        .first()
        .ok_or_else(|| Box::<dyn std::error::Error>::from("empty state path"))?;
    let second = path
        .get(1)
        .ok_or_else(|| Box::<dyn std::error::Error>::from("short state path"))?;
    builder.begin_map(Some(KeyRef::Field(*first)))?;
    builder.scalar(Some(KeyRef::Field(*second)), ValueRef::Text(state))?;
    builder.end()?;
    builder.end()?;
    let detail = if complete {
        CapturedDetail::Complete
    } else {
        CapturedDetail::Missing(DetailMissingReason::Truncated)
    };
    Ok(CapturedResource::new(key, builder.finish()?, detail))
}

pub fn full_fixture() -> FixtureResult<CapturedInventory> {
    let mut schemas = Vec::with_capacity(Subject::ALL.len());
    let mut fields = Vec::with_capacity(Subject::ALL.len());
    let mut scopes = Vec::new();
    let mut resources = Vec::new();
    for subject in Subject::ALL {
        schemas.push(kind_schema(subject)?);
        fields.push(subject_field(subject)?);
        for (account, region) in [("111111111111", "us-east-1"), ("222222222222", "us-west-2")] {
            scopes.push(CapturedScope::new(
                AccountId::parse(account)?,
                Region::parse(region)?,
                Kind::parse(subject.catalog_kind())?,
                CapturedCoverage::Complete,
            ));
        }
        for (id, state, complete) in [
            ("a", "running", true),
            ("b", "stopped", true),
            ("c", "running", true),
            ("d", "pending", false),
        ] {
            resources.push(resource(
                subject,
                if id == "a" || id == "b" {
                    "111111111111"
                } else {
                    "222222222222"
                },
                if id == "a" || id == "b" {
                    "us-east-1"
                } else {
                    "us-west-2"
                },
                &format!("{id}-{}", subject.pack_number()),
                state,
                complete,
            )?);
        }
    }
    Ok(CapturedInventory::new(
        fixture_contract(),
        schemas,
        fields,
        scopes,
        resources,
    )?)
}

pub fn instances_fixture() -> FixtureResult<CapturedInventory> {
    full_fixture()
}
