use std::{collections::BTreeSet, path::Path, sync::OnceLock};

use anyhow::{ensure, Context, Result};
use catalog_tool::{kind_map, names, overlay, runtime_catalog, smithy};

#[path = "catalog/parallel.rs"]
mod parallel;
pub(super) use parallel::ProbePlan;

pub(super) const KIND: &str = "AWS::EC2::Instance";
pub(super) const VOLUME_KIND: &str = "AWS::EC2::Volume";
pub(super) const BUCKET_KIND: &str = "AWS::S3::Bucket";
const ACCOUNT_KIND: &str = "AWS::ApiOnly::Account";
const REGION_KIND: &str = "AWS::ApiOnly::Region";

pub(super) fn build(directory: &Path) -> Result<Vec<u8>> {
    static CATALOG: OnceLock<Result<Vec<u8>, String>> = OnceLock::new();
    match CATALOG.get_or_init(|| build_catalog(directory).map_err(|error| format!("{error:#}"))) {
        Ok(bytes) => Ok(bytes.clone()),
        Err(error) => anyhow::bail!("{error}"),
    }
}

fn build_catalog(directory: &Path) -> Result<Vec<u8>> {
    create_model(
        directory,
        "ec2",
        "2016-11-15",
        "ec2-2016-11-15.json",
        "EC2",
        &["DescribeInstances", "DescribeVolumes", "DescribeRegions"],
    )?;
    create_model(
        directory,
        "s3",
        "2006-03-01",
        "s3-2006-03-01.json",
        "S3",
        &["ListBuckets"],
    )?;
    create_model(
        directory,
        "sts",
        "2011-06-15",
        "sts-2011-06-15.json",
        "STS",
        &["GetCallerIdentity"],
    )?;
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let registry = smithy::Registry::parse(&std::fs::read_to_string(
        root.join("catalog/field-ids.txt"),
    )?)?;
    let base = smithy::build_catalog(directory, &registry, "official-aws-sdk-fixtures")?;
    let checked = overlay::check_policies(
        directory,
        &policies()?,
        &catalog_tool::classes::DenyList::builtin(),
    )?;
    let mappings = MappingSource::compile(&names::Exceptions::none())?;
    let endpoints = catalog_tool::endpoints::verified_endpoints(directory)?;
    runtime_catalog::augment(&base, &checked, &mappings, &endpoints).map_err(Into::into)
}
fn create_model(
    directory: &Path,
    service: &str,
    version: &str,
    file: &str,
    sdk_id: &str,
    operations_to_keep: &[&str],
) -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let source = root
        .join(".local/aws-models/models")
        .join(service)
        .join("service")
        .join(version)
        .join(file);
    let mut model: serde_json::Value = serde_json::from_slice(&std::fs::read(&source)?)
        .with_context(|| format!("read official {service} Smithy model"))?;
    let shapes = model
        .get_mut("shapes")
        .and_then(serde_json::Value::as_object_mut)
        .context("official Smithy shapes")?;
    let operations = service_operations(shapes, sdk_id)?;
    let selected = operations
        .iter()
        .filter(|reference| {
            reference
                .get("target")
                .and_then(serde_json::Value::as_str)
                .is_some_and(|target| {
                    operations_to_keep
                        .iter()
                        .any(|operation| target.ends_with(&format!("#{operation}")))
                })
        })
        .cloned()
        .collect::<Vec<_>>();
    ensure!(
        selected.len() == operations_to_keep.len(),
        "official operation missing: {service}"
    );
    let selected_shapes = selected
        .iter()
        .filter_map(|reference| {
            reference
                .get("target")
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned)
        })
        .collect::<BTreeSet<_>>();
    *service_operations(shapes, sdk_id)? = selected;
    shapes.retain(|name, shape| {
        shape.get("type").and_then(serde_json::Value::as_str) != Some("operation")
            || selected_shapes.contains(name.as_str())
    });
    let destination = directory
        .join("models")
        .join(service)
        .join("service")
        .join(version);
    std::fs::create_dir_all(&destination)?;
    std::fs::write(destination.join(file), serde_json::to_vec(&model)?)?;
    Ok(())
}
fn service_operations<'a>(
    shapes: &'a mut serde_json::Map<String, serde_json::Value>,
    sdk_id: &str,
) -> Result<&'a mut Vec<serde_json::Value>> {
    let service_shape = shapes
        .iter()
        .find_map(|(name, shape)| {
            (shape.get("type").and_then(serde_json::Value::as_str) == Some("service")
                && shape
                    .pointer("/traits/aws.api#service/sdkId")
                    .and_then(serde_json::Value::as_str)
                    == Some(sdk_id))
            .then(|| name.clone())
        })
        .context("official Smithy service shape")?;
    shapes
        .get_mut(&service_shape)
        .and_then(|shape| shape.get_mut("operations"))
        .and_then(serde_json::Value::as_array_mut)
        .context("official service operations")
}

pub(super) fn probe_plan(roots: u16) -> Result<parallel::ProbePlan> {
    parallel::probe_plan(roots)
}

pub(super) fn selectors(operations: u16) -> Vec<String> {
    parallel::selectors(operations)
}

pub(super) fn field(name: &str) -> Result<inventory_core::record::FieldId> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    smithy::Registry::parse(&std::fs::read_to_string(
        root.join("catalog/field-ids.txt"),
    )?)?
    .id(name)
    .with_context(|| format!("fixture field {name}"))
}

fn policies() -> Result<Vec<overlay::ServiceOverlay>> {
    let ec2 = enumeration(
        overlay::Scope::Region,
        overlay::ItemSelector::Nested(overlay::NestedItems {
            parents: overlay::MemberPath::new("Reservations")?,
            items: overlay::MemberPath::new("Instances")?,
            owner: overlay::MemberPath::new("OwnerId")?,
        }),
        overlay::Identity::Key(vec![overlay::MemberPath::new("InstanceId")?]),
        overlay::Paginator::Token(overlay::TokenPair::new(
            overlay::MemberPath::new("NextToken")?,
            overlay::MemberPath::new("NextToken")?,
        )),
    );
    let volumes = enumeration(
        overlay::Scope::Region,
        overlay::ItemSelector::Member(overlay::MemberPath::new("Volumes")?),
        overlay::Identity::Key(vec![overlay::MemberPath::new("VolumeId")?]),
        overlay::Paginator::Token(overlay::TokenPair::new(
            overlay::MemberPath::new("NextToken")?,
            overlay::MemberPath::new("NextToken")?,
        )),
    );
    let regions = enumeration(
        overlay::Scope::Account,
        overlay::ItemSelector::Member(overlay::MemberPath::new("Regions")?),
        overlay::Identity::Key(vec![overlay::MemberPath::new("RegionName")?]),
        overlay::Paginator::None,
    );
    let mut buckets = enumeration(
        overlay::Scope::Account,
        overlay::ItemSelector::Member(overlay::MemberPath::new("Buckets")?),
        overlay::Identity::Template("arn:{partition}:s3:::{Name}".to_owned()),
        overlay::Paginator::Token(overlay::TokenPair::new(
            overlay::MemberPath::new("ContinuationToken")?,
            overlay::MemberPath::new("ContinuationToken")?,
        )),
    );
    buckets.queryable = vec![
        overlay::MemberPath::new("Name")?,
        overlay::MemberPath::new("BucketRegion")?,
        overlay::MemberPath::new("CreationDate")?,
    ];
    buckets.fixed.insert(
        overlay::MemberPath::new("MaxBuckets")?,
        overlay::FixedValue::Integer(10_000),
    );
    let identity = enumeration(
        overlay::Scope::Account,
        overlay::ItemSelector::Root,
        overlay::Identity::Key(vec![overlay::MemberPath::new("Account")?]),
        overlay::Paginator::None,
    );
    Ok(vec![
        overlay::ServiceOverlay::new(
            "ec2",
            vec![
                ("DescribeInstances", ec2),
                ("DescribeVolumes", volumes),
                ("DescribeRegions", regions),
            ],
        )?,
        overlay::ServiceOverlay::new("s3", vec![("ListBuckets", buckets)])?,
        overlay::ServiceOverlay::new("sts", vec![("GetCallerIdentity", identity)])?,
    ])
}

fn enumeration(
    scope: overlay::Scope,
    items: overlay::ItemSelector,
    identity: overlay::Identity,
    paginator: overlay::Paginator,
) -> overlay::OperationOverlay {
    let mut operation = overlay::OperationOverlay::default();
    operation.class = Some(overlay::OverlayClass::Enumerate);
    operation.scope = Some(scope);
    operation.items = Some(items);
    operation.identity = Some(identity);
    operation.paginator = Some(paginator);
    operation
}

struct MappingSource;

impl MappingSource {
    fn compile(exceptions: &names::Exceptions) -> Result<kind_map::KindMap> {
        const CFN: &[kind_map::CfnMapping<'static>] = &[
            kind_map::CfnMapping::canonical("AWS::EC2::Instance"),
            kind_map::CfnMapping::canonical("AWS::EC2::Volume"),
            kind_map::CfnMapping::canonical("AWS::S3::Bucket"),
        ];
        const API_ONLY: &[kind_map::ApiOnlyMapping<'static>] = &[
            kind_map::ApiOnlyMapping {
                kind: ACCOUNT_KIND,
                reason: "AWS STS caller identity bootstrap",
            },
            kind_map::ApiOnlyMapping {
                kind: REGION_KIND,
                reason: "AWS EC2 enabled-region bootstrap",
            },
        ];
        const OPERATIONS: &[kind_map::OperationMapping<'static>] = &[
            kind_map::OperationMapping {
                service: "ec2",
                operation: "DescribeInstances",
                kind: KIND,
            },
            kind_map::OperationMapping {
                service: "ec2",
                operation: "DescribeVolumes",
                kind: VOLUME_KIND,
            },
            kind_map::OperationMapping {
                service: "ec2",
                operation: "DescribeRegions",
                kind: REGION_KIND,
            },
            kind_map::OperationMapping {
                service: "s3",
                operation: "ListBuckets",
                kind: BUCKET_KIND,
            },
            kind_map::OperationMapping {
                service: "sts",
                operation: "GetCallerIdentity",
                kind: ACCOUNT_KIND,
            },
        ];
        const BOOTSTRAPS: &[kind_map::BootstrapMapping<'static>] = &[
            kind_map::BootstrapMapping::AccountIdentity {
                service: "sts",
                operation: "GetCallerIdentity",
                account_path: "Account",
            },
            kind_map::BootstrapMapping::RegionDiscovery {
                service: "ec2",
                operation: "DescribeRegions",
                regions_path: "Regions",
                region_name_path: "RegionName",
                opt_in_status_path: Some("OptInStatus"),
            },
        ];
        let source = kind_map::MappingSource {
            version: 1,
            reviewed: "2026-11-30",
            reviewer: "Fleet SDK fixture",
            default_unmapped_reason: None,
            cfn: CFN,
            api_only: API_ONLY,
            operations: OPERATIONS,
            relations: &[],
            parent_relations: &[],
            compound_relations: &[],
            additional_emissions: &[],
            relation_targets: &[],
            bootstraps: BOOTSTRAPS,
        };
        source.compile(exceptions).map_err(Into::into)
    }
}
