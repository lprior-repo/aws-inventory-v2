use super::*;
const STS_MODEL: &str = r#"{"smithy":"2.0","shapes":{
"com.amazonaws.sts#Service":{"type":"service","version":"2011-06-15","operations":[{"target":"com.amazonaws.sts#GetCallerIdentity"}],"traits":{"aws.api#service":{"sdkId":"STS","endpointPrefix":"sts","arnNamespace":"sts"},"aws.auth#sigv4":{"name":"sts"},"aws.protocols#awsQuery":{}}},
"com.amazonaws.sts#GetCallerIdentity":{"type":"operation","output":{"target":"com.amazonaws.sts#GetCallerIdentityOutput"},"traits":{"smithy.api#http":{"method":"POST","uri":"/"}}},
"com.amazonaws.sts#GetCallerIdentityOutput":{"type":"structure","members":{"Account":{"target":"smithy.api#String"},"Arn":{"target":"smithy.api#String"},"UserId":{"target":"smithy.api#String"}}}
}}"#;
const EC2_BOOTSTRAP_MODEL: &str = r#"{"smithy":"2.0","shapes":{
"com.amazonaws.ec2#Service":{"type":"service","version":"2016-11-15","operations":[{"target":"com.amazonaws.ec2#DescribeRegions"}],"traits":{"aws.api#service":{"sdkId":"EC2","endpointPrefix":"ec2","arnNamespace":"ec2"},"aws.auth#sigv4":{"name":"ec2"},"aws.protocols#ec2Query":{}}},
"com.amazonaws.ec2#DescribeRegions":{"type":"operation","output":{"target":"com.amazonaws.ec2#DescribeRegionsOutput"},"traits":{"smithy.api#http":{"method":"POST","uri":"/"}}},
"com.amazonaws.ec2#DescribeRegionsOutput":{"type":"structure","members":{"Regions":{"target":"com.amazonaws.ec2#RegionList","traits":{"smithy.api#xmlName":"regionInfo"}}}},
"com.amazonaws.ec2#RegionList":{"type":"list","member":{"target":"com.amazonaws.ec2#Region","traits":{"smithy.api#xmlName":"item"}}},
"com.amazonaws.ec2#Region":{"type":"structure","members":{"RegionName":{"target":"smithy.api#String","traits":{"smithy.api#xmlName":"regionName"}},"Endpoint":{"target":"smithy.api#String","traits":{"smithy.api#xmlName":"endpoint"}},"OptInStatus":{"target":"smithy.api#String","traits":{"smithy.api#xmlName":"optInStatus"}}}}
}}"#;
const EC2_MODEL: &str = r#"{"smithy":"2.0","shapes":{
"com.amazonaws.ec2#Service":{"type":"service","version":"2016-11-15","operations":[{"target":"com.amazonaws.ec2#DescribeRegions"},{"target":"com.amazonaws.ec2#DescribeInstances"}],"traits":{"aws.api#service":{"sdkId":"EC2","endpointPrefix":"ec2","arnNamespace":"ec2"},"aws.auth#sigv4":{"name":"ec2"},"aws.protocols#ec2Query":{}}},
"com.amazonaws.ec2#DescribeRegions":{"type":"operation","output":{"target":"com.amazonaws.ec2#DescribeRegionsOutput"},"traits":{"smithy.api#http":{"method":"POST","uri":"/"}}},
"com.amazonaws.ec2#DescribeRegionsOutput":{"type":"structure","members":{"Regions":{"target":"com.amazonaws.ec2#RegionList","traits":{"smithy.api#xmlName":"regionInfo"}}}},
"com.amazonaws.ec2#RegionList":{"type":"list","member":{"target":"com.amazonaws.ec2#Region","traits":{"smithy.api#xmlName":"item"}}},
"com.amazonaws.ec2#Region":{"type":"structure","members":{"RegionName":{"target":"smithy.api#String","traits":{"smithy.api#xmlName":"regionName"}},"Endpoint":{"target":"smithy.api#String","traits":{"smithy.api#xmlName":"endpoint"}},"OptInStatus":{"target":"smithy.api#String","traits":{"smithy.api#xmlName":"optInStatus"}}}},
"com.amazonaws.ec2#DescribeInstances":{"type":"operation","input":{"target":"com.amazonaws.ec2#DescribeInstancesInput"},"output":{"target":"com.amazonaws.ec2#DescribeInstancesOutput"},"traits":{"smithy.api#http":{"method":"POST","uri":"/"},"smithy.api#paginated":{"inputToken":"NextToken","outputToken":"NextToken","items":"Reservations","pageSize":"MaxResults"}}},
"com.amazonaws.ec2#DescribeInstancesInput":{"type":"structure","members":{"MaxResults":{"target":"smithy.api#Integer"},"NextToken":{"target":"smithy.api#String"}}},
"com.amazonaws.ec2#DescribeInstancesOutput":{"type":"structure","members":{"Reservations":{"target":"com.amazonaws.ec2#ReservationList","traits":{"smithy.api#xmlName":"reservationSet"}},"NextToken":{"target":"smithy.api#String","traits":{"smithy.api#xmlName":"nextToken"}}}},
"com.amazonaws.ec2#ReservationList":{"type":"list","member":{"target":"com.amazonaws.ec2#Reservation","traits":{"smithy.api#xmlName":"item"}}},
"com.amazonaws.ec2#Reservation":{"type":"structure","members":{"OwnerId":{"target":"smithy.api#String","traits":{"smithy.api#xmlName":"ownerId"}},"Instances":{"target":"com.amazonaws.ec2#InstanceList","traits":{"smithy.api#xmlName":"instancesSet"}}}},
"com.amazonaws.ec2#InstanceList":{"type":"list","member":{"target":"com.amazonaws.ec2#Instance","traits":{"smithy.api#xmlName":"item"}}},
"com.amazonaws.ec2#Instance":{"type":"structure","members":{"InstanceId":{"target":"smithy.api#String","traits":{"smithy.api#xmlName":"instanceId"}},"Tags":{"target":"com.amazonaws.ec2#TagList","traits":{"smithy.api#xmlName":"tagSet"}}}},
"com.amazonaws.ec2#TagList":{"type":"list","member":{"target":"com.amazonaws.ec2#Tag","traits":{"smithy.api#xmlName":"item"}}},
"com.amazonaws.ec2#Tag":{"type":"structure","members":{"Key":{"target":"smithy.api#String","traits":{"smithy.api#xmlName":"key"}},"Value":{"target":"smithy.api#String","traits":{"smithy.api#xmlName":"value"}}}}
}}"#;
const ROUTE53_MODEL: &str = r#"{"smithy":"2.0","shapes":{
"com.amazonaws.route53#Service":{"type":"service","version":"2013-04-01","operations":[{"target":"com.amazonaws.route53#ListTrafficPolicyInstances"}],"traits":{"aws.api#service":{"sdkId":"Route 53","endpointPrefix":"route53","arnNamespace":"route53"},"aws.auth#sigv4":{"name":"route53"},"aws.protocols#restXml":{}}},
"com.amazonaws.route53#ListTrafficPolicyInstances":{"type":"operation","input":{"target":"com.amazonaws.route53#ListTrafficPolicyInstancesInput"},"output":{"target":"com.amazonaws.route53#ListTrafficPolicyInstancesResponse"},"traits":{"smithy.api#http":{"method":"GET","uri":"/2013-04-01/trafficpolicyinstances"}}},
"com.amazonaws.route53#ListTrafficPolicyInstancesInput":{"type":"structure","members":{"HostedZoneIdMarker":{"target":"smithy.api#String","traits":{"smithy.api#httpQuery":"hostedzoneid"}},"TrafficPolicyInstanceNameMarker":{"target":"smithy.api#String","traits":{"smithy.api#httpQuery":"trafficpolicyinstancename"}},"TrafficPolicyInstanceTypeMarker":{"target":"com.amazonaws.route53#RrType","traits":{"smithy.api#httpQuery":"trafficpolicyinstancetype"}},"MaxItems":{"target":"smithy.api#Integer","traits":{"smithy.api#httpQuery":"maxitems"}}}},
"com.amazonaws.route53#ListTrafficPolicyInstancesResponse":{"type":"structure","members":{"TrafficPolicyInstances":{"target":"com.amazonaws.route53#TrafficPolicyInstances"},"HostedZoneIdMarker":{"target":"smithy.api#String"},"TrafficPolicyInstanceNameMarker":{"target":"smithy.api#String"},"TrafficPolicyInstanceTypeMarker":{"target":"com.amazonaws.route53#RrType"},"IsTruncated":{"target":"smithy.api#Boolean"},"MaxItems":{"target":"smithy.api#Integer"}}},
"com.amazonaws.route53#TrafficPolicyInstances":{"type":"list","member":{"target":"com.amazonaws.route53#TrafficPolicyInstance","traits":{"smithy.api#xmlName":"TrafficPolicyInstance"}}},
"com.amazonaws.route53#TrafficPolicyInstance":{"type":"structure","members":{"Id":{"target":"smithy.api#String"},"HostedZoneId":{"target":"smithy.api#String"},"Name":{"target":"smithy.api#String"},"TTL":{"target":"smithy.api#Long"},"State":{"target":"smithy.api#String"},"Message":{"target":"smithy.api#String"},"TrafficPolicyId":{"target":"smithy.api#String"},"TrafficPolicyVersion":{"target":"smithy.api#Integer"},"TrafficPolicyType":{"target":"com.amazonaws.route53#RrType"}}},
"com.amazonaws.route53#RrType":{"type":"string","traits":{"smithy.api#enum":[{"value":"A"},{"value":"AAAA"},{"value":"CAA"},{"value":"CNAME"},{"value":"DS"},{"value":"HTTPS"},{"value":"MX"},{"value":"NAPTR"},{"value":"NS"},{"value":"PTR"},{"value":"SOA"},{"value":"SPF"},{"value":"SRV"},{"value":"SSHFP"},{"value":"SVCB"},{"value":"TLSA"},{"value":"TXT"}]}}
}}"#;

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

fn route53_fixture_policy() -> Result<overlay::ServiceOverlay> {
    let mut instances = bootstrap_plan(overlay::Scope::Account, "TrafficPolicyInstances", "Id")?;
    instances.paginator = Some(overlay::Paginator::Tokens {
        pairs: [
            ("HostedZoneIdMarker", "HostedZoneIdMarker", true),
            (
                "TrafficPolicyInstanceNameMarker",
                "TrafficPolicyInstanceNameMarker",
                false,
            ),
            (
                "TrafficPolicyInstanceTypeMarker",
                "TrafficPolicyInstanceTypeMarker",
                false,
            ),
        ]
        .into_iter()
        .map(|(input, output, optional)| {
            let mut pair = overlay::TokenPair::new(
                overlay::MemberPath::new(input)?,
                overlay::MemberPath::new(output)?,
            );
            pair.optional = optional;
            Ok(pair)
        })
        .collect::<Result<Vec<_>>>()?,
        truncated: Some(overlay::MemberPath::new("IsTruncated")?),
    });
    instances.fixed.insert(
        overlay::MemberPath::new("MaxItems")?,
        overlay::FixedValue::Integer(5),
    );
    Ok(overlay::ServiceOverlay::new(
        "route-53",
        vec![("ListTrafficPolicyInstances", instances)],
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

fn ec2_instance_fixture_policy() -> Result<overlay::ServiceOverlay> {
    let instances = overlay::embedded()?
        .iter()
        .find(|service| service.service() == "ec2")
        .and_then(|service| service.operations().get("DescribeInstances"))
        .cloned()
        .context("missing embedded EC2 DescribeInstances policy")?;
    Ok(overlay::ServiceOverlay::new(
        "ec2",
        vec![
            (
                "DescribeRegions",
                bootstrap_plan(overlay::Scope::Region, "Regions", "RegionName")?,
            ),
            ("DescribeInstances", instances),
        ],
    )?)
}

const KINDS: kind_map::MappingSource<'static> = kind_map::MappingSource {
    version: 1,
    reviewed: "2026-11-15",
    reviewer: "SDK pagination contract fixture",
    default_unmapped_reason: None,
    cfn: &[],
    relations: &[],
    parent_relations: &[],
    compound_relations: &[],
    additional_emissions: &[],
    relation_targets: &[],
    api_only: &[
        kind_map::ApiOnlyMapping {
            kind: "AWS::ApiOnly::SweepAccount",
            reason: "Account bootstrap fixture.",
        },
        kind_map::ApiOnlyMapping {
            kind: "AWS::ApiOnly::SweepRegion",
            reason: "Region bootstrap fixture.",
        },
        kind_map::ApiOnlyMapping {
            kind: "AWS::EC2::Instance",
            reason: "Uses the committed EC2 instance kind identity.",
        },
        kind_map::ApiOnlyMapping {
            kind: "AWS::Route53::TrafficPolicyInstance",
            reason: "Uses the committed Route 53 traffic-policy instance kind identity.",
        },
    ],
    operations: &[
        kind_map::OperationMapping {
            service: "sts",
            operation: "GetCallerIdentity",
            kind: "AWS::ApiOnly::SweepAccount",
        },
        kind_map::OperationMapping {
            service: "ec2",
            operation: "DescribeRegions",
            kind: "AWS::ApiOnly::SweepRegion",
        },
        kind_map::OperationMapping {
            service: "ec2",
            operation: "DescribeInstances",
            kind: "AWS::EC2::Instance",
        },
        kind_map::OperationMapping {
            service: "route-53",
            operation: "ListTrafficPolicyInstances",
            kind: "AWS::Route53::TrafficPolicyInstance",
        },
    ],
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
};

fn assert_fixture_metadata(bytes: &[u8]) -> Result<()> {
    let catalog = RuntimeCatalog::from_bytes(bytes)?;
    anyhow::ensure!(catalog.plans().len() >= 3);
    let route53 = catalog
        .lookup("route-53", "ListTrafficPolicyInstances")
        .context("Route 53 traffic-policy instance plan absent")?;
    check_eq!(route53.purpose(), &PlanPurpose::Enumeration);
    let registry = committed_registry()?;
    let pagination = route53.pagination();
    check_eq!(pagination.tokens.len(), 3);
    for (token, (field, optional)) in pagination.tokens.iter().zip([
        ("HostedZoneIdMarker", true),
        ("TrafficPolicyInstanceNameMarker", false),
        ("TrafficPolicyInstanceTypeMarker", false),
    ]) {
        check_eq!(
            token.request_path.as_ref(),
            [registry.id(field).with_context(|| field.to_owned())?]
        );
        check_eq!(
            token.response_path.as_ref(),
            [registry.id(field).with_context(|| field.to_owned())?]
        );
        check_eq!(token.optional, optional, "{field}");
    }
    check_eq!(
        pagination.truncated_path.as_deref(),
        Some([registry.id("IsTruncated").context("IsTruncated")?].as_slice())
    );
    Ok(())
}

fn committed_registry() -> Result<smithy::Registry> {
    Ok(smithy::Registry::parse(include_str!(
        "../../../catalog/field-ids.txt"
    ))?)
}

pub(super) fn committed_field(name: &str) -> Result<FieldId> {
    committed_registry()?
        .id(name)
        .with_context(|| format!("committed production field {name} is absent"))
}

fn write_model(source: &Path, service: &str, version: &str, model: &str) -> Result<()> {
    let directory = source
        .join("models")
        .join(service)
        .join("service")
        .join(version);
    std::fs::create_dir_all(&directory)?;
    std::fs::write(directory.join("model.json"), model)?;
    Ok(())
}

fn write_profile(root: &tempfile::TempDir) -> Result<(PathBuf, PathBuf)> {
    let credentials = root.path().join("credentials");
    let config = root.path().join("config");
    std::fs::write(
        &credentials,
        "[pagination]\naws_access_key_id=AKIPAGINATIONCONTRACT\naws_secret_access_key=local-only-pagination-secret\n",
    )?;
    std::fs::write(&config, "[profile pagination]\nregion=us-east-1\n")?;
    Ok((credentials, config))
}

pub(super) struct Fixture {
    pub(super) root: tempfile::TempDir,
    catalog: PathBuf,
    pub(super) database: TestDatabase,
    credentials: PathBuf,
    config: PathBuf,
}

impl Fixture {
    #[cfg(feature = "memory-shadow")]
    pub(super) async fn initialize_schema(&self) -> Result<()> {
        let bytes = std::fs::read(&self.catalog)?;
        let runtime = RuntimeCatalog::from_bytes(&bytes)?;
        let registry = SchemaRegistry::new(&bytes, runtime.schemas().to_vec())?;
        let store = PgStore::create(
            &inventory_engine::inventory::DatabaseUrl::parse(self.database.url())?,
            registry,
            PgWriteConfig::default(),
        )
        .await?;
        store.close().await;
        Ok(())
    }

    pub(super) async fn create() -> Result<Self> {
        let root = tempfile::tempdir()?;
        let source = root.path().join("source");
        write_model(&source, "sts", "2011-06-15", STS_MODEL)?;
        write_model(&source, "ec2", "2016-11-15", EC2_BOOTSTRAP_MODEL)?;
        write_model(&source, "route-53", "2013-04-01", ROUTE53_MODEL)?;
        let checked = overlay::check_policies(
            &source,
            &[
                sts_fixture_policy()?,
                ec2_fixture_policy()?,
                route53_fixture_policy()?,
            ],
            &catalog_tool::classes::DenyList::builtin(),
        )?;
        let registry = committed_registry()?;
        let base = smithy::build_catalog(&source, &registry, "route-53-pagination-fixture")?;
        let kinds = KINDS.compile(&names::Exceptions::none())?;
        let endpoints = BTreeMap::from([
            ("sts".to_owned(), verified_endpoint_for("sts")?),
            ("ec2".to_owned(), verified_endpoint_for("ec2")?),
            ("route-53".to_owned(), verified_endpoint_for("route-53")?),
        ]);
        let catalog = root.path().join("fixture.catalog");
        let bytes = runtime_catalog::augment(&base, &checked, &kinds, &endpoints)?;
        assert_fixture_metadata(&bytes)?;
        std::fs::write(&catalog, bytes)?;
        let (credentials, config) = write_profile(&root)?;
        let database = TestDatabase::create(&admin_url()?).await?;
        Ok(Self {
            root,
            catalog,
            database,
            credentials,
            config,
        })
    }
    pub(super) async fn create_ec2() -> Result<Self> {
        let root = tempfile::tempdir()?;
        let source = root.path().join("source");
        write_model(&source, "sts", "2011-06-15", STS_MODEL)?;
        write_model(&source, "ec2", "2016-11-15", EC2_MODEL)?;
        let checked = overlay::check_policies(
            &source,
            &[sts_fixture_policy()?, ec2_instance_fixture_policy()?],
            &catalog_tool::classes::DenyList::builtin(),
        )?;
        let registry = committed_registry()?;
        let base = smithy::build_catalog(&source, &registry, "nested-ec2-consumer-fixture")?;
        let kinds = KINDS.compile(&names::Exceptions::none())?;
        let endpoints = BTreeMap::from([
            ("sts".to_owned(), verified_endpoint_for("sts")?),
            ("ec2".to_owned(), verified_endpoint_for("ec2")?),
        ]);
        let catalog = root.path().join("fixture.catalog");
        let bytes = runtime_catalog::augment(&base, &checked, &kinds, &endpoints)?;
        let runtime = RuntimeCatalog::from_bytes(&bytes)?;
        let instances = runtime
            .lookup("ec2", "DescribeInstances")
            .context("nested EC2 plan absent")?;
        ensure!(
            matches!(
                instances.items(),
                inventory_core::catalog::runtime::ItemPlan::Nested { .. }
            ),
            "DescribeInstances did not compile as a nested item plan"
        );
        std::fs::write(&catalog, bytes)?;
        let (credentials, config) = write_profile(&root)?;
        let database = TestDatabase::create(&admin_url()?).await?;
        Ok(Self {
            root,
            catalog,
            database,
            credentials,
            config,
        })
    }
    pub(super) fn owner_field(&self) -> Result<FieldId> {
        let bytes = std::fs::read(&self.catalog)?;
        let catalog = RuntimeCatalog::from_bytes(&bytes)?;
        let plan = catalog
            .lookup("ec2", "DescribeInstances")
            .context("nested EC2 plan absent")?;
        match plan.items() {
            inventory_core::catalog::runtime::ItemPlan::Nested { owner, .. } => Ok(*owner),
            _ => anyhow::bail!("DescribeInstances plan is not nested"),
        }
    }

    pub(super) fn spawn(&self, peer: &Peer, resume: bool) -> Result<Child> {
        self.spawn_mode(peer, resume, false)
    }

    pub(super) fn spawn_mode(
        &self,
        peer: &Peer,
        resume: bool,
        memory_shadow: bool,
    ) -> Result<Child> {
        let database_url = if memory_shadow {
            let separator = if self.database.url().contains('?') {
                '&'
            } else {
                '?'
            };
            format!(
                "{}{separator}options=-c%20synchronous_commit%3Doff",
                self.database.url(),
            )
        } else {
            self.database.url().to_owned()
        };
        let mut command = Command::new(env!("CARGO_BIN_EXE_aws-inventory"));
        command
            .env_clear()
            .envs(std::env::var_os("SystemRoot").map(|value| ("SystemRoot", value)))
            .env("HOME", self.root.path())
            .env("AWS_CONFIG_FILE", &self.config)
            .env("AWS_SHARED_CREDENTIALS_FILE", &self.credentials)
            .env("AWS_EC2_METADATA_DISABLED", "true")
            .args(["sweep", "--database"])
            .arg(database_url)
            .arg("--catalog")
            .arg(&self.catalog)
            .args(["--profile", "pagination", "--region", REGION, "--endpoint"])
            .arg(&peer.endpoint)
            .arg("--ca-bundle")
            .arg(&peer.ca)
            .args(["--max-pages", "20"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        if resume {
            command.arg("--resume");
        }
        if memory_shadow {
            command
                .arg("--memory-shadow")
                .env("INVENTORY_BENCH_REPORT_WRITER_SYNC_COMMIT", "1");
        }
        command.spawn().context("launching public sweep binary")
    }

    pub(super) async fn collect(&self, peer: &Peer, resume: bool) -> Result<Output> {
        self.collect_mode(peer, resume, false).await
    }

    pub(super) async fn collect_mode(
        &self,
        peer: &Peer,
        resume: bool,
        memory_shadow: bool,
    ) -> Result<Output> {
        let mut child = self.spawn_mode(peer, resume, memory_shadow)?;
        match tokio::time::timeout(DEADLINE, child.wait()).await {
            Ok(status) => {
                status?;
            }
            Err(deadline) => {
                child
                    .kill()
                    .await
                    .context("killing and reaping timed-out sweep")?;
                return Err(deadline.into());
            }
        }
        Ok(tokio::time::timeout(DEADLINE, child.wait_with_output()).await??)
    }
}

fn verified_endpoint_for(service: &str) -> Result<endpoints::VerifiedEndpoint> {
    let url = format!("https://{service}.invalid");
    let properties =
        json!({"authSchemes":[{"name":"sigv4","signingName":service,"signingRegion":REGION}]});
    let endpoint = json!({"url":url,"properties":properties});
    let document = json!({"version":"1.0","parameters":{"Region":{"type":"string"}},"rules":[{"type":"endpoint","conditions":[],"endpoint":endpoint}]});
    let rules = endpoints::RuleSet::parse(Path::new("fixture-endpoint.json"), &document)?;
    let cases = serde_json::from_value::<Vec<endpoints::Case>>(
        json!([{"params":{"Region":REGION},"expect":{"endpoint":endpoint}}]),
    )?;
    rules
        .run_cases(&cases)?
        .verified_endpoint(Some(service))
        .map_err(|error| anyhow::anyhow!("fixture endpoint derivation failed: {error:?}"))
}
