mod batches;
mod dependencies;
mod identity;
mod reporting;
pub use reporting::{run_report, run_report_with_concurrency};
mod materialize;
#[path = "runner/oracle.rs"]
mod oracle;
#[cfg(test)]
mod tests;
mod values;
#[cfg(test)]
mod values_tests;

use super::{
    ScenarioSeedOracle, SeedResourceIdentity, SeedResourcePair, TypedSeedOracle,
    config::{MutationPermit, SeedConfig, SeedError},
    model::{
        PreparedInput, PreparedInputValue, PreparedRelationship, PreparedStep, SeedModels,
        SeedOperation,
    },
    scenario::{SeedScenario, default_scenario},
    sdk,
};
use aws_credential_types::{Credentials, provider::SharedCredentialsProvider};
use futures_util::TryStreamExt;
use inventory_core::{
    catalog::runtime::RuntimeCatalog,
    inventory::{AccountId, Edge, EdgeSource, Kind, Region, ResourceId, ResourceKey},
    record::{FieldId, Record, Value, ValueRef},
};
use inventory_sdk_runtime::{
    Context, ContextOptions, DEFAULT_MAX_BODY_BYTES, HttpClientOptions, shared_http_client,
};
use inventory_wire::Services;
use oracle::{select_value, text_path, validate_oracle_plan, value_path};
use std::time::Duration;
use tokio_util::sync::CancellationToken;

pub async fn run_seed(
    catalog: &RuntimeCatalog<'_>,
    config: SeedConfig,
    credentials: &Credentials,
) -> Result<TypedSeedOracle, SeedError> {
    run_scenario(catalog, &config, credentials, default_scenario()?).await
}

pub async fn run_scenario(
    catalog: &RuntimeCatalog<'_>,
    config: &SeedConfig,
    credentials: &Credentials,
    scenario: SeedScenario,
) -> Result<TypedSeedOracle, SeedError> {
    let models = preflight(catalog, &scenario)?;
    validate_oracle_plan(&models)?;
    let services = wire_services(catalog)?;
    let context = seed_context(config, credentials).await?;
    execute_scenario(&models, &services, config, &context)
        .await?
        .oracle(&models.relationships)
}

pub async fn run_data_scenario(
    catalog: &RuntimeCatalog<'_>,
    config: &SeedConfig,
    credentials: &Credentials,
    scenario: SeedScenario,
) -> Result<ScenarioSeedOracle, SeedError> {
    let models = preflight(catalog, &scenario)?;
    let services = wire_services(catalog)?;
    let context = seed_context(config, credentials).await?;
    execute_scenario(&models, &services, config, &context)
        .await?
        .generic_oracle(&models.relationships)
}

pub(super) fn preflight<'a>(
    catalog: &RuntimeCatalog<'a>,
    scenario: &SeedScenario,
) -> Result<SeedModels<'a>, SeedError> {
    let models = SeedModels::load(catalog, scenario)?;
    validate_dispatch(catalog, &models)?;
    Ok(models)
}

fn wire_services<'a>(catalog: &RuntimeCatalog<'a>) -> Result<Services<'a>, SeedError> {
    Services::from_runtime_seed(catalog).map_err(|error| SeedError::Message(error.to_string()))
}

fn validate_dispatch(
    catalog: &RuntimeCatalog<'_>,
    models: &SeedModels<'_>,
) -> Result<(), SeedError> {
    std::iter::once(models.caller)
        .chain(models.steps.iter().map(|step| step.operation))
        .try_for_each(|operation| validate_operation(catalog, operation))
}

fn validate_operation(
    catalog: &RuntimeCatalog<'_>,
    operation: SeedOperation<'_>,
) -> Result<(), SeedError> {
    let service = operation.service.name()?;
    let name = operation.operation.name()?;
    if catalog.lookup(service, name).is_some() {
        return Ok(());
    }
    if !include_str!("seed-only.tsv")
        .lines()
        .any(|line| line.split_once('\t') == Some((service, name)))
    {
        return Err(SeedError::Invalid(
            "operation is neither a catalog read nor an approved seed operation",
        ));
    }
    inventory_wire::supports(catalog.catalog(), service, name)
        .then_some(())
        .ok_or(SeedError::Invalid(
            "approved seed operation is not supported by inventory-wire",
        ))
}

async fn seed_context(
    config: &SeedConfig,
    credentials: &Credentials,
) -> Result<Context, SeedError> {
    let http_client = shared_http_client(HttpClientOptions {
        extra_ca_pem: Some(config.ca_bundle.clone()),
        ..HttpClientOptions::default()
    })?;
    let region = aws_types::region::Region::new(config.region.as_str().to_owned());
    let credentials_provider = SharedCredentialsProvider::new(credentials.clone());
    let sdk_config = aws_types::SdkConfig::builder()
        .region(region.clone())
        .credentials_provider(credentials_provider.clone())
        .build();
    Ok(Context::new(
        ContextOptions {
            region,
            endpoint_url: Some(config.endpoint.clone()),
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

async fn execute_scenario(
    models: &SeedModels<'_>,
    services: &Services<'_>,
    config: &SeedConfig,
    sdk_context: &Context,
) -> Result<SeedState, SeedError> {
    let context = SeedContext {
        models,
        services,
        sdk_context,
        mutation_permit: config.mutation_permit(),
    };
    let (account, partition) = caller_account(&context).await?;
    let state = SeedState::new(
        account,
        config.region.clone(),
        partition,
        models.steps.len(),
    );
    let steps = models.steps.iter().map(Ok::<_, SeedError>);
    futures_util::stream::iter(steps)
        .try_fold(state, |mut item_state, step| async {
            execute_step(&mut item_state, step, &context).await?;
            Ok(item_state)
        })
        .await
}

struct SeedContext<'c, 'm> {
    models: &'c SeedModels<'m>,
    services: &'c Services<'m>,
    sdk_context: &'c Context,
    mutation_permit: &'c MutationPermit,
}

struct SeedOutput {
    step: super::scenario::StepId,
    resources: SeedResources,
    record: Record,
}

enum SeedResources {
    None,
    One(SeedResourceIdentity),
    List(Vec<SeedResourceIdentity>),
}

impl SeedResources {
    fn as_slice(&self) -> &[SeedResourceIdentity] {
        match self {
            Self::None => &[],
            Self::One(resource) => std::slice::from_ref(resource),
            Self::List(resources) => resources,
        }
    }
}

struct SeedState {
    account: AccountId,
    region: Region,
    partition: String,
    outputs: Vec<Option<SeedOutput>>,
}

impl SeedState {
    fn new(account: AccountId, region: Region, partition: String, step_count: usize) -> Self {
        Self {
            account,
            region,
            partition,
            outputs: std::iter::repeat_with(|| None).take(step_count).collect(),
        }
    }

    fn accepted_output(&self, step: super::StepId) -> Option<&SeedOutput> {
        self.outputs.get(usize::from(step.0))?.as_ref()
    }
}

async fn caller_account(context: &SeedContext<'_, '_>) -> Result<(AccountId, String), SeedError> {
    let input = sdk::input_value(std::iter::empty::<(Vec<FieldId>, Value)>())?;
    let response = sdk::call(
        context.mutation_permit,
        context.services,
        context.sdk_context,
        context.models.caller,
        input,
    )
    .await?;
    identity::caller_identity(
        &text_path(response.root(), &context.models.caller_account)?,
        &text_path(response.root(), &context.models.caller_arn)?,
    )
}

async fn execute_step(
    state: &mut SeedState,
    step: &PreparedStep<'_>,
    context: &SeedContext<'_, '_>,
) -> Result<(), SeedError> {
    let output = prepare_output(state, step, context).await?;
    record_output(state, output)
}

async fn prepare_output(
    state: &SeedState,
    step: &PreparedStep<'_>,
    context: &SeedContext<'_, '_>,
) -> Result<SeedOutput, SeedError> {
    let inputs = step
        .inputs
        .iter()
        .map(|input| materialize_input(state, input))
        .collect::<Result<Vec<_>, _>>()?;
    let response = call_until_ready(step, context, &inputs).await?;
    validate_response(&response, step, &inputs)?;
    let resources = match &step.resource {
        Some(resource) => identity::resources(state, step.id, resource, &response, &inputs)?,
        None => SeedResources::None,
    };
    Ok(SeedOutput {
        step: step.id,
        resources,
        record: response,
    })
}

const READY_ATTEMPTS: u32 = 50;
const READY_DELAY: std::time::Duration = std::time::Duration::from_millis(100);

fn ready_retry(attempt: u32, code: &str, retry_on: Option<&str>) -> bool {
    attempt < READY_ATTEMPTS && retry_on.is_some_and(|expected| expected == code)
}

async fn call_until_ready(
    step: &PreparedStep<'_>,
    context: &SeedContext<'_, '_>,
    inputs: &[(Vec<FieldId>, Value)],
) -> Result<Record, SeedError> {
    let mut attempt = 1;
    loop {
        match call_step(step, context, inputs).await {
            Err(SeedError::Rejected { code, .. })
                if ready_retry(attempt, code.as_str(), step.retry_on.as_deref()) =>
            {
                attempt = attempt.saturating_add(1);
                tokio::time::sleep(READY_DELAY).await;
            }
            result => return result,
        }
    }
}

async fn call_step(
    step: &PreparedStep<'_>,
    context: &SeedContext<'_, '_>,
    inputs: &[(Vec<FieldId>, Value)],
) -> Result<Record, SeedError> {
    let input = sdk::input_value(inputs.iter().cloned())?;
    sdk::call(
        context.mutation_permit,
        context.services,
        context.sdk_context,
        step.operation,
        input,
    )
    .await
}

fn record_output(state: &mut SeedState, output: SeedOutput) -> Result<(), SeedError> {
    let (slot, prior_outputs) = state
        .outputs
        .get_mut(..=usize::from(output.step.0))
        .and_then(|outputs| outputs.split_last_mut())
        .ok_or(SeedError::Invalid(
            "seed output step exceeds scenario bounds",
        ))?;
    let resources = output.resources.as_slice();
    let previous = || {
        prior_outputs
            .iter()
            .flatten()
            .flat_map(|prior| prior.resources.as_slice())
    };
    if resources.iter().enumerate().any(|(index, resource)| {
        resources
            .iter()
            .take(index)
            .chain(previous())
            .any(|prior| prior.key == resource.key)
    }) {
        return Err(SeedError::Invalid(
            "seed operation returned a duplicate resource identity",
        ));
    }
    *slot = Some(output);
    Ok(())
}

fn validate_exact_identity(expected: Option<&str>, identity: &ResourceId) -> Result<(), SeedError> {
    if expected.is_some_and(|item_expected| item_expected != identity.as_str()) {
        return Err(SeedError::Invalid(
            "seed operation returned an unexpected exact identity",
        ));
    }
    Ok(())
}

fn materialize_input(
    state: &SeedState,
    input: &PreparedInput,
) -> Result<(Vec<FieldId>, Value), SeedError> {
    let value = values::materialize(state, &input.value)?;
    Ok((input.path.clone(), value))
}

fn validate_response(
    response: &Record,
    step: &PreparedStep<'_>,
    inputs: &[(Vec<FieldId>, Value)],
) -> Result<(), SeedError> {
    step.checks.iter().try_for_each(|check| {
        let sent = inputs
            .iter()
            .find(|(path, _)| path == &check.input_path)
            .map(|(_, value)| value)
            .ok_or(SeedError::Invalid("response check input is missing"))?;
        if value_path(response.root(), &check.output_path)?.to_value()? != *sent {
            return Err(SeedError::Invalid(
                "modeled response did not confirm its requested input",
            ));
        }
        Ok(())
    })
}
