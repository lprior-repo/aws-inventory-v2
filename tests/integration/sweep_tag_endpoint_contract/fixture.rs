use super::*;
use catalog_tool::{endpoints, kind_map, names, overlay, runtime_catalog, smithy};
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_engine::inventory::{DatabaseUrl, PgStore, PgWriteConfig, SchemaRegistry};
use std::{
    collections::{BTreeMap, HashSet},
    process::{Output, Stdio},
};
use tokio::process::{Child, Command};

fn copy_official_model(
    source: &Path,
    destination: &Path,
    service: &str,
    version: &str,
    file: &str,
    sdk_id: &str,
    operations: &[&str],
) -> Result<()> {
    let source_model = source
        .join("models")
        .join(service)
        .join("service")
        .join(version)
        .join(file);
    let bytes = std::fs::read(&source_model)
        .with_context(|| format!("reading {}", source_model.display()))?;
    let mut model: serde_json::Value = serde_json::from_slice(&bytes)
        .with_context(|| format!("parsing {}", source_model.display()))?;
    let shapes = model
        .get_mut("shapes")
        .and_then(serde_json::Value::as_object_mut)
        .context("official model shapes")?;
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
        .context("official service shape")?;
    let selected_targets: HashSet<String> = {
        let operations_list = shapes
            .get_mut(&service_shape)
            .and_then(|shape| shape.get_mut("operations"))
            .and_then(serde_json::Value::as_array_mut)
            .context("official service operations")?;
        let selected: Vec<serde_json::Value> = operations_list
            .iter()
            .filter(|reference| {
                reference
                    .get("target")
                    .and_then(serde_json::Value::as_str)
                    .is_some_and(|target| {
                        operations
                            .iter()
                            .any(|operation| target.ends_with(&format!("#{operation}")))
                    })
            })
            .cloned()
            .collect();
        anyhow::ensure!(
            selected.len() == operations.len(),
            "selected official operations missing for {service}"
        );
        let targets = selected
            .iter()
            .filter_map(|reference| reference.get("target").and_then(serde_json::Value::as_str))
            .map(str::to_owned)
            .collect();
        *operations_list = selected;
        targets
    };
    // Overlay validation walks operation shapes, not only the service operation list. Keep the
    // chosen operations and all supporting non-operation shapes in this copied fixture.
    shapes.retain(|name, shape| {
        shape.get("type").and_then(serde_json::Value::as_str) != Some("operation")
            || selected_targets.contains(name)
    });
    let destination = destination
        .join("models")
        .join(service)
        .join("service")
        .join(version);
    std::fs::create_dir_all(&destination)?;
    std::fs::write(destination.join(file), serde_json::to_vec(&model)?)?;
    Ok(())
}

const IAM_OPERATIONS: &[kind_map::OperationMapping] = &[
    kind_map::OperationMapping {
        service: "sts",
        operation: "GetCallerIdentity",
        kind: "AWS::ApiOnly::TagAccount",
    },
    kind_map::OperationMapping {
        service: "ec2",
        operation: "DescribeRegions",
        kind: "AWS::ApiOnly::TagRegion",
    },
    kind_map::OperationMapping {
        service: "iam",
        operation: "ListRoles",
        kind: PARENT,
    },
];

const APPREGISTRY_OPERATIONS: &[kind_map::OperationMapping] = &[
    kind_map::OperationMapping {
        service: "sts",
        operation: "GetCallerIdentity",
        kind: "AWS::ApiOnly::TagAccount",
    },
    kind_map::OperationMapping {
        service: "ec2",
        operation: "DescribeRegions",
        kind: "AWS::ApiOnly::TagRegion",
    },
    kind_map::OperationMapping {
        service: "service-catalog-appregistry",
        operation: "ListApplications",
        kind: PARENT,
    },
];

fn bootstrap_plan(
    scope: overlay::Scope,
    items: &str,
    identity: &str,
) -> Result<overlay::OperationOverlay> {
    let mut plan = overlay::OperationOverlay::default();
    plan.class = Some(overlay::OverlayClass::Enumerate);
    plan.scope = Some(scope);
    plan.items = Some(overlay::ItemSelector::parse(items)?);
    plan.identity = Some(overlay::Identity::Key(vec![overlay::MemberPath::new(
        identity,
    )?]));
    plan.paginator = Some(overlay::Paginator::None);
    Ok(plan)
}

fn sts_fixture_policy() -> Result<overlay::ServiceOverlay> {
    Ok(overlay::ServiceOverlay::new(
        "sts",
        vec![(
            "GetCallerIdentity",
            bootstrap_plan(overlay::Scope::Account, "$", "Account")?,
        )],
    )?)
}

fn ec2_fixture_policy() -> Result<overlay::ServiceOverlay> {
    Ok(overlay::ServiceOverlay::new(
        "ec2",
        vec![(
            "DescribeRegions",
            bootstrap_plan(overlay::Scope::Region, "Regions", "RegionName")?,
        )],
    )?)
}

fn kind_source(map: bool) -> kind_map::MappingSource<'static> {
    kind_map::MappingSource {
        version: 1,
        reviewed: "2026-11-15",
        reviewer: "Tag consumer regression",
        default_unmapped_reason: None,
        cfn: &[],
        relations: &[],
        parent_relations: &[],
        compound_relations: &[],
        additional_emissions: &[],
        relation_targets: &[],
        api_only: &[
            kind_map::ApiOnlyMapping {
                kind: "AWS::ApiOnly::TagAccount",
                reason: "Bootstrap account",
            },
            kind_map::ApiOnlyMapping {
                kind: "AWS::ApiOnly::TagRegion",
                reason: "Bootstrap region",
            },
            kind_map::ApiOnlyMapping {
                kind: PARENT,
                reason: "Owner metadata",
            },
            kind_map::ApiOnlyMapping {
                kind: OTHER,
                reason: "Different kind with colliding ID",
            },
        ],
        operations: if map {
            APPREGISTRY_OPERATIONS
        } else {
            IAM_OPERATIONS
        },
        bootstraps: &[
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
                opt_in_status_path: None,
            },
        ],
    }
}

fn policy(map: bool) -> Result<overlay::ServiceOverlay> {
    let path = overlay::MemberPath::new;
    let (
        service,
        root,
        item_path,
        identity,
        tag_operation,
        request_input,
        parent_path,
        tag_path,
        scope,
    ) = if map {
        (
            "service-catalog-appregistry",
            "ListApplications",
            "applications",
            "name",
            "ListTagsForResource",
            "resourceArn",
            "arn",
            "tags",
            overlay::Scope::Region,
        )
    } else {
        (
            "iam",
            "ListRoles",
            "Roles",
            "RoleName",
            "ListRoleTags",
            "RoleName",
            "RoleName",
            "Tags",
            overlay::Scope::Region,
        )
    };
    let mut parent = overlay::OperationOverlay::default();
    parent.class = Some(overlay::OverlayClass::Enumerate);
    parent.scope = Some(scope);
    parent.items = Some(overlay::ItemSelector::parse(item_path)?);
    parent.identity = Some(overlay::Identity::Key(vec![overlay::MemberPath::selected(
        identity,
    )?]));
    parent.paginator = Some(if map {
        overlay::Paginator::Tokens {
            pairs: vec![overlay::TokenPair::new(
                path("nextToken")?,
                path("nextToken")?,
            )],
            truncated: None,
        }
    } else {
        overlay::Paginator::Tokens {
            pairs: vec![overlay::TokenPair::new(path("Marker")?, path("Marker")?)],
            truncated: Some(path("IsTruncated")?),
        }
    });
    let selector = if map {
        overlay::TagEndpointSelector::Map {
            path: path(tag_path)?,
        }
    } else {
        overlay::TagEndpointSelector::List {
            path: path(tag_path)?,
            key: path("Key")?,
            value: path("Value")?,
        }
    };
    let tags = overlay::TagEndpoint {
        parents: vec![overlay::TagEndpointParent {
            operation: overlay::OperationName::new(root)?,
            request: overlay::TagEndpointRequest::Member {
                input: path(request_input)?,
                parent: path(parent_path)?,
            },
        }],
        selector,
    }
    .operation(
        scope,
        if map {
            overlay::Paginator::None
        } else {
            overlay::Paginator::Tokens {
                pairs: vec![overlay::TokenPair::new(path("Marker")?, path("Marker")?)],
                truncated: Some(path("IsTruncated")?),
            }
        },
    )?;
    Ok(overlay::ServiceOverlay::new(
        service,
        vec![(root, parent), (tag_operation, tags)],
    )?)
}

pub(super) struct Fixture {
    pub root: tempfile::TempDir,
    pub database: TestDatabase,
    catalog: PathBuf,
    credentials: PathBuf,
    config: PathBuf,
}
impl Fixture {
    pub async fn create(map: bool) -> Result<Self> {
        let root = tempfile::tempdir()?;
        let source = root.path().join("source");
        let official = Path::new(env!("CARGO_MANIFEST_DIR")).join(".local/aws-models");
        copy_official_model(
            &official,
            &source,
            "sts",
            "2011-06-15",
            "sts-2011-06-15.json",
            "STS",
            &["GetCallerIdentity"],
        )?;
        copy_official_model(
            &official,
            &source,
            "ec2",
            "2016-11-15",
            "ec2-2016-11-15.json",
            "EC2",
            &["DescribeRegions"],
        )?;
        if map {
            copy_official_model(
                &official,
                &source,
                "service-catalog-appregistry",
                "2020-06-24",
                "service-catalog-appregistry-2020-06-24.json",
                "Service Catalog AppRegistry",
                &["ListApplications", "ListTagsForResource"],
            )?;
        } else {
            copy_official_model(
                &official,
                &source,
                "iam",
                "2010-05-08",
                "iam-2010-05-08.json",
                "IAM",
                &["ListRoles", "ListRoleTags"],
            )?;
        }
        let checked = overlay::check_policies(
            &source,
            &[policy(map)?, sts_fixture_policy()?, ec2_fixture_policy()?],
            &catalog_tool::classes::DenyList::builtin(),
        )?;
        let registry_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("catalog/field-ids.txt");
        let registry_text = std::fs::read_to_string(&registry_path)
            .with_context(|| format!("reading {}", registry_path.display()))?;
        let registry = smithy::Registry::parse(&registry_text)?;
        let base =
            smithy::build_catalog(&source, &registry, "production-field-registry-tag-contract")?;
        let kinds = kind_source(map).compile(&names::Exceptions::none())?;
        let (parent_service, parent_signing) = if map {
            ("service-catalog-appregistry", "servicecatalog")
        } else {
            ("iam", "iam")
        };
        let endpoints = BTreeMap::from([
            ("sts".to_owned(), endpoint("sts", "sts")?),
            ("ec2".to_owned(), endpoint("ec2", "ec2")?),
            (
                parent_service.to_owned(),
                endpoint(parent_service, parent_signing)?,
            ),
        ]);
        let bytes = runtime_catalog::augment(&base, &checked, &kinds, &endpoints)?;
        let catalog = root.path().join("fixture.catalog");
        std::fs::write(&catalog, bytes)?;
        let credentials = root.path().join("credentials");
        let config = root.path().join("config");
        std::fs::write(
            &credentials,
            "[tags]\naws_access_key_id=AKIATAGCONTRACT\naws_secret_access_key=local-only-tag-secret\n",
        )?;
        std::fs::write(&config, "[profile tags]\nregion=us-east-1\n")?;
        let database = TestDatabase::create(&admin_url()?).await?;
        let catalog_bytes = std::fs::read(&catalog)?;
        let runtime = RuntimeCatalog::from_bytes(&catalog_bytes)?;
        let registry = SchemaRegistry::new(&catalog_bytes, runtime.schemas().to_vec())?;
        let store = PgStore::create(
            &DatabaseUrl::parse(database.url())?,
            registry,
            PgWriteConfig::default(),
        )
        .await?;
        store.close().await;
        let pool = sqlx::postgres::PgPoolOptions::new()
            .max_connections(1)
            .connect(database.url())
            .await?;
        let content_hash = vec![0_u8; 32];
        sqlx::query("INSERT INTO inventory.resources(account,region,kind,id,name,content_hash,first_seen,last_changed) VALUES($1,$2,$3,$4,NULL,$5,1,1)")
            .bind(ACCOUNT).bind(REGION).bind(OTHER).bind("same-id").bind(&content_hash).execute(&pool).await?;
        sqlx::query("INSERT INTO inventory.resources(account,region,kind,id,name,content_hash,first_seen,last_changed) VALUES($1,$2,$3,$4,NULL,$5,1,1)")
            .bind(ACCOUNT).bind(REGION).bind(PARENT).bind("same-id").bind(&content_hash).execute(&pool).await?;
        // Keep the unrelated kind rooted in a durable, previously observed
        // scope. A bare resource is a sweep candidate and the normal global
        // completion pass correctly retires it as unobserved.
        let mut unrelated_scope = Vec::new();
        for field in [ACCOUNT, REGION, "fixture", "ListIndependent"] {
            unrelated_scope.extend_from_slice(&u32::try_from(field.len())?.to_be_bytes());
            unrelated_scope.extend_from_slice(field.as_bytes());
        }
        unrelated_scope.push(0);
        inventory_engine::inventory::decode_scope_key(&unrelated_scope)?;
        sqlx::query("INSERT INTO inventory.resource_scopes(account,region,kind,id,scope_key,last_seen,missing_complete,observed_sweep,completed_sweep) VALUES($1,$2,$3,$4,$5,1,0,'fixture','fixture')")
            .bind(ACCOUNT).bind(REGION).bind(OTHER).bind("same-id").bind(&unrelated_scope).execute(&pool).await?;
        sqlx::query("INSERT INTO inventory.tags(account,region,kind,id,tag_key,tag_value) VALUES($1,$2,$3,$4,'known','old')")
            .bind(ACCOUNT).bind(REGION).bind(PARENT).bind("same-id").execute(&pool).await?;
        sqlx::query("INSERT INTO inventory.tags(account,region,kind,id,tag_key,tag_value) VALUES($1,$2,$3,$4,'other','kept')")
            .bind(ACCOUNT).bind(REGION).bind(OTHER).bind("same-id").execute(&pool).await?;
        pool.close().await;
        Ok(Self {
            root,
            database,
            catalog,
            credentials,
            config,
        })
    }
    pub fn spawn(&self, peer: &peer::Peer, resume: bool, max_pages: u32) -> Result<Child> {
        let mut command = Command::new(env!("CARGO_BIN_EXE_aws-inventory"));
        command
            .env_clear()
            .env("HOME", self.root.path())
            .env("AWS_CONFIG_FILE", &self.config)
            .env("AWS_SHARED_CREDENTIALS_FILE", &self.credentials)
            .env("AWS_EC2_METADATA_DISABLED", "true")
            .env("INVENTORY_SWEEP_DATABASE", self.database.url())
            .arg("sweep")
            .arg("--catalog")
            .arg(&self.catalog)
            .args(["--profile", "tags", "--region", REGION, "--endpoint"])
            .arg(&peer.endpoint)
            .arg("--ca-bundle")
            .arg(&peer.ca)
            .arg("--max-pages")
            .arg(max_pages.to_string())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        if resume {
            command.arg("--resume");
        }
        command.spawn().context("launching signed tag collector")
    }
    pub async fn collect(&self, peer: &peer::Peer, resume: bool, max_pages: u32) -> Result<Output> {
        let child = self.spawn(peer, resume, max_pages)?;
        let output = match tokio::time::timeout(DEADLINE, child.wait_with_output()).await {
            Ok(output) => output?,
            Err(error) => {
                // `wait_with_output` owns the child; dropping its future
                // triggers the configured kill-on-drop guard.
                return Err(error.into());
            }
        };
        Ok(output)
    }
}

fn endpoint(service: &str, signing_name: &str) -> Result<endpoints::VerifiedEndpoint> {
    let url = "https://fixture.invalid";
    let properties =
        json!({"authSchemes":[{"name":"sigv4","signingName":signing_name,"signingRegion":REGION}]});
    let document = json!({"version":"1.0","parameters":{"Region":{"type":"string"}},"rules":[{"type":"endpoint","conditions":[],"endpoint":{"url":url,"properties":properties}}]});
    let rules = endpoints::RuleSet::parse(Path::new("tag-endpoint.json"), &document)?;
    let cases = serde_json::from_value::<Vec<endpoints::Case>>(
        json!([{"params":{"Region":REGION},"expect":{"endpoint":{"url":url,"properties":properties}}}]),
    )?;
    rules
        .run_cases(&cases)?
        .verified_endpoint(Some(service))
        .map_err(|error| anyhow::anyhow!("fixture endpoint error: {error:?}"))
}
