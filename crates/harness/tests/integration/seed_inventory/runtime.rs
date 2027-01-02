use super::{ACCOUNT, REGION, TestResult};
use aws_credential_types::{Credentials, provider::SharedCredentialsProvider};
use inventory_core::{
    catalog::runtime::RuntimeCatalog,
    catalog::{Member, Service, Target},
    record::{Value, ValueRef},
};
use inventory_harness::{
    emulator::Emulator,
    inventory_seed::{ScenarioSeedOracle, SeedConfig, SeedScenario, run_data_scenario},
};
use inventory_sdk_runtime::{
    Context, ContextOptions, DEFAULT_MAX_BODY_BYTES, HttpClientOptions, shared_http_client,
};
use std::{
    collections::BTreeMap,
    error::Error,
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::sync::Semaphore;
use tokio_util::sync::CancellationToken;

pub(super) static NATIVE_SLOT: Semaphore = Semaphore::const_new(1);

pub(super) struct NativeRuntime {
    work: tempfile::TempDir,
    emulator: Emulator,
    catalog: Vec<u8>,
    pub(super) credentials: Credentials,
}

impl NativeRuntime {
    pub(super) fn start() -> TestResult<Self> {
        let binary = match std::env::var_os("INVENTORY_EMULATOR_BINARY") {
            Some(path) => PathBuf::from(path),
            None => {
                let path =
                    workspace().join(".local/runtime/unpacked/opt/aws-emulator/bin/aws-emulator");
                if !path.try_exists()? {
                    return Err(format!(
                        "native seed requires INVENTORY_EMULATOR_BINARY or an installed emulator at {}",
                        path.display()
                    )
                    .into());
                }
                path
            }
        };
        let work = tempfile::tempdir()?;
        let emulator = Emulator::start(&binary, work.path(), 300)?;
        let credentials = credentials(emulator.credentials())?;
        let catalog = std::fs::read(catalog_path())?;
        RuntimeCatalog::from_bytes(&catalog)?;
        Ok(Self {
            work,
            emulator,
            catalog,
            credentials,
        })
    }

    pub(super) async fn assert_organization_features(&self) -> TestResult {
        let catalog = RuntimeCatalog::from_bytes(&self.catalog)?;
        let plan = catalog
            .lookup("organizations", "DescribeOrganization")
            .ok_or("organization operation is missing from catalog")?;
        let service = plan.service();
        let organization_field =
            output_member(service, plan.operation().output()?, "Organization")?;
        let Target::Shape(organization_shape) = organization_field.target else {
            return Err("organization output member is not structured".into());
        };
        let feature_field =
            output_member(service, Target::Shape(organization_shape), "FeatureSet")?;
        let context = self.sdk_context("organization-features").await?;
        let services = inventory_wire::Services::from_runtime(&catalog)?;
        let page = inventory_wire::invoke(
            &services,
            &context,
            inventory_wire::OperationTarget {
                service: "organizations",
                operation: "DescribeOrganization",
                signing_name: None,
            },
            Value::Map(BTreeMap::new()),
        )
        .await?;
        let organization = page
            .record
            .root()
            .get_field(organization_field.id)?
            .ok_or("organization response omitted Organization")?;
        let ValueRef::Map(map_organization) = organization else {
            return Err("organization response is not a structure".into());
        };
        let feature_set = map_organization
            .get_field(feature_field.id)?
            .ok_or("organization response omitted FeatureSet")?;
        let ValueRef::Text(text_feature_set) = feature_set else {
            return Err("organization FeatureSet is not text".into());
        };
        assert_eq!(text_feature_set, "ALL");
        Ok(())
    }

    pub(super) async fn sdk_context(&self, _label: &str) -> TestResult<Context> {
        let http_client = shared_http_client(HttpClientOptions {
            extra_ca_pem: Some(std::fs::read(self.emulator.ca_bundle())?),
            ..HttpClientOptions::default()
        })?;
        let region = aws_types::region::Region::new(REGION);
        let credentials_provider = SharedCredentialsProvider::new(self.credentials.clone());
        let sdk_config = aws_types::SdkConfig::builder()
            .region(region.clone())
            .credentials_provider(credentials_provider.clone())
            .build();
        Ok(Context::new(
            ContextOptions {
                region,
                endpoint_url: Some(self.emulator.endpoint().to_owned()),
                credentials_provider,
                regional_call_scopes: Vec::new(),
                timeout: Duration::from_secs(30),
                max_body_bytes: DEFAULT_MAX_BODY_BYTES,
                cancellation: CancellationToken::new(),
                statistics: None,
                http_client: Some(http_client),
            },
            sdk_config,
        )
        .await?)
    }

    pub(super) async fn seed(&self, scenario: SeedScenario) -> TestResult<ScenarioSeedOracle> {
        if scenario
            .steps()
            .iter()
            .any(|step| step.service == "organizations" && step.operation == "DescribeOrganization")
        {
            self.assert_organization_features().await?;
        }
        let catalog = RuntimeCatalog::from_bytes(&self.catalog)?;
        let config = SeedConfig::new(self.emulator.endpoint(), self.emulator.ca_bundle(), REGION)?;
        let oracle = run_data_scenario(&catalog, &config, &self.credentials, scenario).await?;
        assert_eq!(oracle.account_id.as_str(), ACCOUNT);
        assert_eq!(oracle.region.as_str(), REGION);
        Ok(oracle)
    }

    pub(super) fn work(&self) -> &Path {
        self.work.path()
    }
    pub(super) fn emulator(&self) -> &Emulator {
        &self.emulator
    }
    pub(super) fn stop(self) -> TestResult {
        self.emulator.stop()?;
        Ok(())
    }
}

pub(super) fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

pub(super) fn catalog_path() -> PathBuf {
    workspace().join("catalog/aws-api.catalog")
}

fn credentials(path: &Path) -> TestResult<Credentials> {
    let text = std::fs::read_to_string(path)?;
    let (id, secret, token) = text.lines().filter_map(|line| line.split_once('=')).fold(
        (None, None, None),
        |(id, secret, token), (key, value)| {
            let present_value = Some(value.trim());
            match key.trim() {
                "aws_access_key_id" => (present_value, secret, token),
                "aws_secret_access_key" => (id, present_value, token),
                "aws_session_token" => (id, secret, present_value),
                _ => (id, secret, token),
            }
        },
    );
    Ok(Credentials::new(
        id.ok_or("owned emulator credentials lack access key")?,
        secret.ok_or("owned emulator credentials lack secret key")?,
        token.map(str::to_owned),
        None,
        "native-seed-test",
    ))
}
fn output_member<'a>(
    service: Service<'a>,
    target: Target,
    name: &str,
) -> Result<Member<'a>, Box<dyn Error>> {
    let Target::Shape(index) = target else {
        return Err("modeled output member is not structured".into());
    };
    let shape = service
        .shape(index)?
        .ok_or("modeled output shape is missing")?;
    for candidate in shape.members()? {
        let member = candidate?;
        if member.name()? == name {
            return Ok(member);
        }
    }
    Err("modeled output member is missing".into())
}
