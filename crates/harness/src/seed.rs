use crate::inventory_seed::SeedConfig;
use aws_config::BehaviorVersion;
use aws_credential_types::{Credentials, provider::SharedCredentialsProvider};
use inventory_sdk_runtime::{HttpClientOptions, shared_http_client};
use serde_json::{Value, json};
use std::path::Path;

use crate::HarnessError;

const SEED_POLL_LIMIT: u8 = 40;
const SEED_POLL_INTERVAL: std::time::Duration = std::time::Duration::from_millis(150);

struct SeededTopic {
    name: String,
    identifier: String,
}

fn require_seed(prefix: &str, count: usize) -> Result<(), HarnessError> {
    if count == 0 || count > 20 || !prefix.starts_with("inventory-page-") {
        return Err(HarnessError::invalid(
            "Cloud Control seeding needs 1..=20 topics and an inventory-page- prefix",
        ));
    }
    Ok(())
}

async fn create_topic(
    client: &aws_sdk_cloudcontrol::Client,
    name: &str,
) -> Result<String, HarnessError> {
    let created = client
        .create_resource()
        .type_name("AWS::SNS::Topic")
        .desired_state(serde_json::json!({"TopicName":name}).to_string())
        .send()
        .await
        .map_err(sdk)?;
    let event = created
        .progress_event()
        .ok_or_else(|| HarnessError::invalid("create returned no progress event"))?;
    if let Some(identifier) = completed_identifier(event)? {
        return Ok(identifier.to_owned());
    }
    let token = event
        .request_token()
        .ok_or_else(|| HarnessError::invalid("create returned no request token"))?;
    wait_until_available(client, token).await
}

async fn listed_identifiers(
    client: &aws_sdk_cloudcontrol::Client,
) -> Result<Vec<String>, HarnessError> {
    let mut token = None;
    let mut seen = std::collections::BTreeSet::new();
    let mut identifiers = Vec::new();
    for _ in 0..1_000 {
        let listed = client
            .list_resources()
            .type_name("AWS::SNS::Topic")
            .set_next_token(token)
            .send()
            .await
            .map_err(sdk)?;
        for item in listed.resource_descriptions() {
            let id = item
                .identifier()
                .filter(|id| !id.is_empty())
                .ok_or_else(|| HarnessError::invalid("missing topic identifier"))?;
            identifiers.push(id.to_owned());
        }
        let Some(next) = listed.next_token().filter(|s| !s.is_empty()) else {
            return Ok(identifiers);
        };
        if !seen.insert(next.to_owned()) {
            return Err(HarnessError::invalid("repeated topic page token"));
        }
        token = Some(next.to_owned());
    }
    Err(HarnessError::invalid("topic page limit exceeded"))
}

fn topic_report(
    prefix: &str,
    topics: &[SeededTopic],
    observed: Vec<String>,
) -> Result<Value, HarnessError> {
    topics.iter().try_for_each(|topic| {
        if observed.contains(&topic.identifier) {
            return Ok(());
        }
        Err(HarnessError::invalid(format!(
            "seeded topic {} ({}) is not listed by the emulator",
            topic.name, topic.identifier
        )))
    })?;
    let names: Vec<&str> = topics.iter().map(|topic| topic.name.as_str()).collect();
    Ok(json!({"prefix": prefix, "topics": names, "listed": observed}))
}

pub async fn cloud_control_topics(prefix: &str, count: usize) -> Result<Value, HarnessError> {
    require_seed(prefix, count)?;
    let config = local_seed_config_from_environment()?;
    let shared = shared_config(&config).await?;
    let client = cloud_control_client(&config, &shared);
    let mut topics = Vec::with_capacity(count);
    for index in 0..count {
        let name = format!("{prefix}-{index}");
        let identifier = create_topic(&client, &name).await?;
        topics.push(SeededTopic { name, identifier });
    }
    let observed = listed_identifiers(&client).await?;
    topic_report(prefix, &topics, observed)
}

async fn progress_event(
    client: &aws_sdk_cloudcontrol::Client,
    token: &str,
) -> Result<aws_sdk_cloudcontrol::types::ProgressEvent, HarnessError> {
    let status = client
        .get_resource_request_status()
        .request_token(token)
        .send()
        .await
        .map_err(sdk)?;
    status
        .progress_event()
        .cloned()
        .ok_or_else(|| HarnessError::invalid("status returned no progress event"))
}

fn completed_identifier(
    event: &aws_sdk_cloudcontrol::types::ProgressEvent,
) -> Result<Option<&str>, HarnessError> {
    match event.operation_status().map(|status| status.as_str()) {
        Some("SUCCESS") => event
            .identifier()
            .filter(|identifier| !identifier.is_empty())
            .map(Some)
            .ok_or_else(|| {
                HarnessError::invalid(
                    "Cloud Control create succeeded without a resource identifier",
                )
            }),
        Some("FAILED") => Err(HarnessError::invalid(format!(
            "Cloud Control create failed: {:?}",
            event.error_code()
        ))),
        _ => Ok(None),
    }
}

async fn wait_until_available(
    client: &aws_sdk_cloudcontrol::Client,
    token: &str,
) -> Result<String, HarnessError> {
    for _ in 0..SEED_POLL_LIMIT {
        let event = progress_event(client, token).await?;
        if let Some(identifier) = completed_identifier(&event)? {
            return Ok(identifier.to_owned());
        }
        tokio::time::sleep(SEED_POLL_INTERVAL).await;
    }
    Err(HarnessError::invalid(
        "Cloud Control resource did not become available",
    ))
}

async fn s3_client(config: &SeedConfig) -> Result<aws_sdk_s3::Client, HarnessError> {
    let shared = shared_config(config).await?;
    Ok(s3_client_with_config(config, &shared))
}

fn cloud_control_client(
    config: &SeedConfig,
    shared: &aws_types::SdkConfig,
) -> aws_sdk_cloudcontrol::Client {
    aws_sdk_cloudcontrol::Client::from_conf(
        aws_sdk_cloudcontrol::config::Builder::from(shared)
            .endpoint_url(config.endpoint())
            .build(),
    )
}

fn s3_client_with_config(config: &SeedConfig, shared: &aws_types::SdkConfig) -> aws_sdk_s3::Client {
    aws_sdk_s3::Client::from_conf(
        aws_sdk_s3::config::Builder::from(shared)
            .endpoint_url(config.endpoint())
            .force_path_style(true)
            .build(),
    )
}

fn require_bucket(name: &str, buckets: &[&str]) -> Result<(), HarnessError> {
    if !buckets.contains(&name) {
        return Err(HarnessError::invalid(
            "seeded bucket is not listed by the emulator",
        ));
    }
    Ok(())
}

pub async fn s3_bucket(name: &str) -> Result<Value, HarnessError> {
    let config = local_seed_config_from_environment()?;
    let client = s3_client(&config).await?;
    client
        .create_bucket()
        .bucket(name)
        .send()
        .await
        .map_err(sdk)?;
    let listed = client.list_buckets().send().await.map_err(sdk)?;
    let buckets: Vec<&str> = listed
        .buckets()
        .iter()
        .filter_map(|bucket| bucket.name())
        .collect();
    require_bucket(name, &buckets)?;
    Ok(json!({"bucket": name, "buckets": buckets}))
}

fn local_seed_config_from_environment() -> Result<SeedConfig, HarnessError> {
    let endpoint = std::env::var("AWS_ENDPOINT_URL").ok();
    let ca_bundle = std::env::var("AWS_CA_BUNDLE")
        .or_else(|_| std::env::var("SSL_CERT_FILE"))
        .ok();
    let region = std::env::var("AWS_REGION")
        .or_else(|_| std::env::var("AWS_DEFAULT_REGION"))
        .ok();
    local_seed_config(endpoint.as_deref(), ca_bundle.as_deref(), region.as_deref())
}

fn local_seed_config(
    endpoint: Option<&str>,
    ca_bundle: Option<&str>,
    region: Option<&str>,
) -> Result<SeedConfig, HarnessError> {
    let inner_endpoint = endpoint.ok_or_else(|| {
        HarnessError::invalid("seed requires loopback AWS_ENDPOINT_URL from the emulator")
    })?;
    let inner_ca_bundle = ca_bundle.ok_or_else(|| {
        HarnessError::invalid(
            "seed requires emulator TLS CA through AWS_CA_BUNDLE or SSL_CERT_FILE",
        )
    })?;
    let resolved_region =
        region.ok_or_else(|| HarnessError::invalid("seed requires AWS_REGION"))?;
    SeedConfig::new(inner_endpoint, Path::new(inner_ca_bundle), resolved_region)
        .map_err(|error| HarnessError::invalid(error.to_string()))
}

async fn shared_config(config: &SeedConfig) -> Result<aws_types::SdkConfig, HarnessError> {
    let credentials = fixture_profile_credentials()?;
    shared_config_for_credentials(config, credentials).await
}

async fn shared_config_for_credentials(
    config: &SeedConfig,
    credentials: Credentials,
) -> Result<aws_types::SdkConfig, HarnessError> {
    let http = shared_http_client(HttpClientOptions {
        native_roots: false,
        extra_ca_pem: Some(config.ca_bundle().to_vec()),
        ..HttpClientOptions::default()
    })
    .map_err(|error| HarnessError::invalid(error.to_string()))?;
    Ok(aws_config::defaults(BehaviorVersion::latest())
        .region(aws_types::region::Region::new(
            config.region().as_str().to_owned(),
        ))
        .credentials_provider(SharedCredentialsProvider::new(credentials))
        .http_client(http)
        .load()
        .await)
}

fn fixture_profile_credentials() -> Result<Credentials, HarnessError> {
    let path = std::env::var_os("AWS_SHARED_CREDENTIALS_FILE")
        .ok_or_else(|| HarnessError::invalid("emulator credentials file is required"))?;
    fixture_profile_credentials_at(Path::new(&path))
}

fn fixture_profile_credentials_at(path: &Path) -> Result<Credentials, HarnessError> {
    let bytes = crate::files::read_bytes(path, 65_536)
        .map_err(|_| HarnessError::invalid("cannot read bounded emulator credentials file"))?;
    let text = std::str::from_utf8(&bytes)
        .map_err(|_| HarnessError::invalid("emulator credentials file must be UTF-8"))?;
    credentials_from_default_profile(text)
}

fn credentials_from_default_profile(text: &str) -> Result<Credentials, HarnessError> {
    let mut in_default = false;
    let mut access_key = None;
    let mut secret_key = None;
    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            in_default = line == "[default]";
            continue;
        }
        if !in_default {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            return Err(HarnessError::invalid(
                "malformed emulator credentials profile",
            ));
        };
        let trimmed_key = key.trim();
        let trimmed_value = value.trim();
        match trimmed_key {
            "aws_access_key_id" if !trimmed_value.is_empty() && access_key.is_none() => {
                access_key = Some(trimmed_value.to_owned());
            }
            "aws_secret_access_key" if !trimmed_value.is_empty() && secret_key.is_none() => {
                secret_key = Some(trimmed_value.to_owned());
            }
            "aws_session_token" | "aws_security_token" | "credential_process" | "role_arn" => {
                return Err(HarnessError::invalid(
                    "emulator credentials must be static fixture credentials",
                ));
            }
            _ => {
                return Err(HarnessError::invalid(
                    "invalid emulator credentials profile",
                ));
            }
        }
    }
    let (Some(present_access_key), Some(present_secret_key)) = (access_key, secret_key) else {
        return Err(HarnessError::invalid(
            "emulator credentials profile lacks static default keys",
        ));
    };
    Ok(Credentials::new(
        present_access_key,
        present_secret_key,
        None,
        None,
        "emulator-fixture-profile",
    ))
}

fn sdk(error: impl std::fmt::Display) -> HarnessError {
    HarnessError::invalid(error.to_string())
}

#[cfg(test)]
mod tests;
