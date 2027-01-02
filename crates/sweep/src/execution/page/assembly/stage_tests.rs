use super::*;
use catalog_tool::smithy::Registry;
mod resume;
use crate::execution::{draining, now_ms, routing};
use crate::input;
use inventory_core::{
    inventory::Region,
    record::{Key, Record, Time, Value, ValueRef},
};
use inventory_engine::inventory::{
    DatabaseUrl, InventoryStore, PageCommit, PgWriteConfig, SchemaRegistry, SweepId, WorkSpec,
};
use inventory_harness::postgres::admin_url;
use std::collections::{BTreeMap, BTreeSet};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;
const TEMPLATE_KIND: &str = "AWS::Proton::ServiceTemplate";
const VERSION_KIND: &str = "AWS::ApiOnly::ProtonServiceTemplateVersion";
const NEXT: &str = "same-cursor";

fn template_arn(name: &str) -> String {
    format!("arn:aws:proton:us-east-1:123456789012:service-template/{name}")
}

fn root_work(
    catalog: &RuntimeCatalog<'_>,
    account: &AccountId,
    home: &RegionId,
    sweep: &SweepId,
) -> TestResult<Vec<WorkSpec>> {
    let mut work = Vec::new();
    for plan in catalog.plans() {
        draining::append_plan_work(
            &draining::RootScopeInput {
                account,
                home,
                sweep,
                regions: &[Region::Regional(home.clone())],
            },
            plan,
            &mut work,
        )?;
    }
    assert_eq!(
        work.len(),
        1,
        "dependent stages must not become roots merely because their base bindings are empty"
    );
    assert_eq!(
        work.first()
            .ok_or("root absent")?
            .scope()
            .operation()
            .as_str(),
        "ListServiceTemplates"
    );
    Ok(work)
}

fn fixture_fields() -> TestResult<Registry> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let source = std::fs::read_to_string(root.join("catalog/field-ids.txt"))?;
    Ok(Registry::parse(&source)?)
}

fn production_key(fields: &Registry, name: &str) -> TestResult<Key> {
    fields
        .id(name)
        .map(Key::Field)
        .ok_or_else(|| format!("fixture field {name} absent").into())
}

fn field_text<'a>(record: &'a Record, name: &str) -> TestResult<Option<&'a str>> {
    let fields = fixture_fields()?;
    let field = fields
        .id(name)
        .ok_or_else(|| format!("fixture field {name} absent"))?;
    Ok(match record.root().get_field(field)? {
        Some(ValueRef::Text(value)) => Some(value),
        None | Some(ValueRef::Null) => None,
        _ => return Err(format!("request field {name} is not text").into()),
    })
}

fn wire_request(
    plan: &CallablePlan<'_>,
    lease: &WorkLease,
    home: &RegionId,
) -> TestResult<PageRequest> {
    let region =
        routing::request_region(plan, lease.scope().region(), home, lease.scope().branch())?;
    let base = Record::from_bytes(lease.bindings().to_vec())?;
    let mut fields = cursor::Cursor::decode(lease.token())?.request_fields(plan.pagination())?;
    if let Some(size) = plan.pagination().page_size.as_ref() {
        fields.push(input::InputField {
            path: size.path.clone(),
            value: size.value(),
        });
    }
    let record = input::merge_input(&base, &fields)?;
    assert_eq!(
        field_text(&record, "nextToken")?,
        lease.token().is_some().then_some(NEXT)
    );
    Ok(PageRequest { record, region })
}

fn native_page(plan: &CallablePlan<'_>, lease: &WorkLease, request: &Record) -> TestResult<Record> {
    let fields = fixture_fields()?;
    let second = lease.token().is_some();
    let mut root = BTreeMap::new();
    if plan.operation_name() == "ListServiceTemplates" {
        insert_template_row(&fields, &mut root, lease, second)?;
    } else {
        insert_version_row(&fields, &mut root, lease, request, second)?;
    }
    if !second {
        root.insert(
            production_key(&fields, "nextToken")?,
            Value::Text(NEXT.to_owned()),
        );
    }
    Ok(Record::encode(&Value::Map(root))?)
}

fn insert_template_row(
    fields: &Registry,
    root: &mut BTreeMap<Key, Value>,
    lease: &WorkLease,
    second: bool,
) -> TestResult {
    assert_eq!(lease.scope().branch(), None);
    let name = if second { "two" } else { "one" };
    root.insert(
        production_key(fields, "templates")?,
        Value::List(vec![Value::Map(BTreeMap::from([
            (
                production_key(fields, "name")?,
                Value::Text(name.to_owned()),
            ),
            (
                production_key(fields, "arn")?,
                Value::Text(template_arn(name)),
            ),
            (
                production_key(fields, "createdAt")?,
                Value::Time(Time::new(1, 0)?),
            ),
            (
                production_key(fields, "lastModifiedAt")?,
                Value::Time(Time::new(1, 0)?),
            ),
        ]))]),
    );
    Ok(())
}

fn insert_version_row(
    fields: &Registry,
    root: &mut BTreeMap<Key, Value>,
    lease: &WorkLease,
    request: &Record,
    second: bool,
) -> TestResult {
    let name = field_text(request, "templateName")?.ok_or("template request binding absent")?;
    let stage = lease.scope().branch().ok_or("version stage absent")?;
    let selected = selected_version(request, stage, name, second)?;
    assert_eq!(
        lease
            .scope()
            .parent()
            .ok_or("stage lost real template parent")?
            .id
            .as_str(),
        template_arn(name)
    );
    root.insert(
        production_key(fields, "templateVersions")?,
        Value::List(vec![Value::Map(BTreeMap::from([
            (
                production_key(fields, "templateName")?,
                Value::Text(selected.name.to_owned()),
            ),
            (
                production_key(fields, "majorVersion")?,
                Value::Text(selected.major.to_owned()),
            ),
            (
                production_key(fields, "minorVersion")?,
                Value::Text(selected.minor.to_owned()),
            ),
            (
                production_key(fields, "status")?,
                Value::Text("PUBLISHED".to_owned()),
            ),
            (
                production_key(fields, "createdAt")?,
                Value::Time(Time::new(1, 0)?),
            ),
            (
                production_key(fields, "lastModifiedAt")?,
                Value::Time(Time::new(1, 0)?),
            ),
            (
                production_key(fields, "arn")?,
                Value::Text(format!(
                    "{}:{}.{}",
                    template_arn(name),
                    selected.major,
                    selected.minor
                )),
            ),
        ]))]),
    );
    Ok(())
}

struct SelectedVersion<'a> {
    major: &'a str,
    minor: &'a str,
    name: &'a str,
}

fn selected_version<'a>(
    request: &'a Record,
    stage: &str,
    name: &'a str,
    second: bool,
) -> TestResult<SelectedVersion<'a>> {
    let version = if second { "2" } else { "1" };
    let selected = match stage {
        "majors" => {
            assert!(
                field_text(request, "majorVersion")?.is_none(),
                "major discovery accidentally became a minor request"
            );
            SelectedVersion {
                major: version,
                minor: "99",
                name: "not-the-requested-template",
            }
        }
        "minors" => SelectedVersion {
            major: field_text(request, "majorVersion")?.ok_or("minor request major absent")?,
            minor: version,
            name,
        },
        _ => return Err("undefined stage reached production assembly".into()),
    };
    Ok(selected)
}

struct ApplyPage<'a, 'catalog, S: InventoryStore> {
    store: &'a S,
    context: &'a Context<'a, 'catalog>,
    plan: &'a CallablePlan<'catalog>,
    lease: WorkLease,
    request: PageRequest,
    response: Record,
}

async fn apply_page<S: InventoryStore>(page: ApplyPage<'_, '_, S>) -> TestResult {
    let ApplyPage {
        store,
        context,
        plan,
        lease,
        request,
        response,
    } = page;
    let inner_response = call::DecodedResponse {
        http_version: None,
        record: response,
        headers: http::HeaderMap::new(),
    };
    let ancestry = super::super::preparation::ancestry(lease.context(), lease.scope().context())?;
    let cursor = cursor::Cursor::decode(lease.token())?;
    let parts = prepare(
        PageSource {
            context,
            lease: &lease,
            plan,
            request: &request,
            ancestry: &ancestry,
        },
        cursor,
        inner_response,
    )
    .await?;
    if lease.scope().branch() == Some("majors") {
        assert!(
            parts.observations.is_empty(),
            "discovery stage emitted a fake latest-minor resource"
        );
        assert_eq!(parts.rows, 0);
        assert_eq!(
            parts.children.len(),
            1,
            "major must feed one minor stage, never itself"
        );
        assert_eq!(
            parts
                .children
                .first()
                .ok_or("minor child absent")?
                .scope()
                .branch(),
            Some("minors")
        );
    }
    let done = parts.next.is_none();
    let continuation_digest = parts
        .next
        .as_ref()
        .and_then(|advance| advance.continuation_digest);
    store
        .commit_page(PageCommit {
            lease,
            observations: parts.observations,
            edges: Vec::new(),
            unresolved: parts.references,
            tags: parts.tags,
            children: parts.children,
            next_token: parts.next.map(|advance| advance.cursor.into_bytes()),
            continuation_digest,
            done,
            observed_at_ms: now_ms()?,
        })
        .await?;
    Ok(())
}

#[test]
fn given_reviewed_local_stages_when_resuming_unknown_or_missing_stage_then_request_and_projection_fail_closed()
-> TestResult {
    let bytes = crate::record::policy_lp_tests::fixture::compiled(
        "proton",
        "2020-07-20",
        &["ListServiceTemplates", "ListServiceTemplateVersions"],
        TEMPLATE_KIND,
    )?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let plan = catalog
        .lookup("proton", "ListServiceTemplateVersions")
        .ok_or("version plan absent")?;
    let home = RegionId::parse("us-east-1")?;
    for branch in [None, Some("missing-stage")] {
        assert!(routing::execution_branch(plan, branch).is_err());
        assert!(
            routing::request_region(plan, &Region::Regional(home.clone()), &home, branch).is_err()
        );
    }
    let ordinary = catalog
        .lookup("proton", "ListServiceTemplates")
        .ok_or("template plan absent")?;
    assert!(routing::execution_branch(ordinary, None)?.is_none());
    assert_eq!(
        routing::request_region(ordinary, &Region::Regional(home.clone()), &home, None)?,
        home
    );
    assert!(routing::execution_branch(ordinary, Some("inherited-source-stage")).is_err());
    assert!(
        routing::request_region(
            ordinary,
            &Region::Regional(home.clone()),
            &home,
            Some("inherited-source-stage")
        )
        .is_err()
    );
    Ok(())
}
