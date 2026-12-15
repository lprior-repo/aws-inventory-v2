use std::sync::Arc;

use http::header::USER_AGENT;
use http::{HeaderMap, HeaderValue};
use inventory_engine::limiter::ApiError;
use rustls::crypto::CryptoProvider;
use rustls::{ClientConfig, ConfigBuilder, NamedGroup, WantsVerifier};

pub(super) const KEY_EXCHANGE_VARIABLE: &str = "INVENTORY_TLS_KEY_EXCHANGE";
const AGENT: &str = "aws-inventory";

pub(super) fn trim(headers: &mut HeaderMap) {
    headers.remove("amz-sdk-invocation-id");
    headers.remove("amz-sdk-request");
    if let Some(agent) = headers.get_mut(USER_AGENT) {
        *agent = HeaderValue::from_static(AGENT);
    }
    if let Some(token) = headers.get_mut("x-amz-security-token") {
        token.set_sensitive(false);
    }
}

fn classical(group: NamedGroup) -> bool {
    matches!(
        group,
        NamedGroup::X25519 | NamedGroup::secp256r1 | NamedGroup::secp384r1 | NamedGroup::secp521r1
    )
}

fn classical_only(choice: Option<&str>) -> Result<bool, ApiError> {
    match choice.map(str::trim) {
        None | Some("default") => Ok(false),
        Some("classical") => Ok(true),
        Some(other) => Err(ApiError::InvalidConfig(format!(
            "{KEY_EXCHANGE_VARIABLE} must be classical or default, not {other}"
        ))),
    }
}

pub(super) fn tls_builder(
    choice: Option<&str>,
) -> Result<ConfigBuilder<ClientConfig, WantsVerifier>, ApiError> {
    let builder = ClientConfig::builder();
    if !classical_only(choice)? {
        return Ok(builder);
    }
    let mut provider = CryptoProvider::clone(builder.crypto_provider());
    provider.kx_groups.retain(|group| classical(group.name()));
    ClientConfig::builder_with_provider(Arc::new(provider))
        .with_safe_default_protocol_versions()
        .map_err(|error| ApiError::InvalidConfig(error.to_string()))
}

#[cfg(test)]
mod tests;
