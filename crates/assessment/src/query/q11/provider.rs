use super::{q03, PinnedRevision};
use sha2::{Digest, Sha256};
use std::{collections::HashSet, fmt::Write as _, future::Future, pin::Pin, sync::Arc};

pub const MAX_PROVIDER_FIELDS: usize = 4;
pub const MAX_PROVIDER_VALUE_BYTES: usize = 128;
pub const MAX_PROVIDER_FACT_BYTES: usize = 66 + 2 * (3 + 64) + 2 * (3 + MAX_PROVIDER_VALUE_BYTES);
pub const MAX_PROVIDER_IDENTIFIERS: usize = q03::MAX_OUTPUT_ROWS;
const MAX_IDENTIFIER_BYTES: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ProviderField {
    Region,
    InstanceType,
    Engine,
    Status,
}

impl ProviderField {
    pub(super) const fn code(self) -> u8 {
        match self {
            Self::Region => 1,
            Self::InstanceType => 2,
            Self::Engine => 3,
            Self::Status => 4,
        }
    }
}

struct ProviderMinimizationKey([u8; 32]);

impl std::fmt::Debug for ProviderMinimizationKey {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("ProviderMinimizationKey([REDACTED])")
    }
}

/// Consent scope for a query. The minimization key must be a caller-managed secret.
#[derive(Debug)]
pub struct ProviderConsent {
    plan_hash: [u8; 32],
    revision_id: String,
    catalog_digest: [u8; 32],
    fields: Vec<ProviderField>,
    minimization_key: ProviderMinimizationKey,
}

impl ProviderConsent {
    pub fn new(
        plan_hash: [u8; 32],
        pinned: &PinnedRevision,
        fields: Vec<ProviderField>,
        minimization_key: [u8; 32],
    ) -> Result<Self, ProviderError> {
        if fields.len() > MAX_PROVIDER_FIELDS
            || fields.iter().enumerate().any(|(index, field)| fields.get(..index).is_some_and(|prior| prior.contains(field))) {
            return Err(ProviderError::InvalidConsent);
        }
        let mut revision_id = String::new();
        revision_id.try_reserve_exact(pinned.revision_id().len()).map_err(|_| ProviderError::InvalidConsent)?;
        revision_id.push_str(pinned.revision_id());
        Ok(Self {
            plan_hash,
            revision_id,
            catalog_digest: *pinned.catalog_digest(),
            fields,
            minimization_key: ProviderMinimizationKey(minimization_key),
        })
    }

    pub(super) fn matches(
        &self,
        plan_hash: &[u8; 32],
        pinned: &PinnedRevision,
        fields: &[ProviderField],
    ) -> bool {
        &self.plan_hash == plan_hash && self.revision_id == pinned.revision_id()
            && self.catalog_digest == *pinned.catalog_digest() && self.fields == fields
    }
}

pub trait ProviderAdapter {
    fn fetch_minimized<'a>(&'a mut self, request: &'a ProviderRequest) -> ProviderFuture<'a>;
}

pub type ProviderFuture<'a> = Pin<Box<dyn Future<Output = Result<Vec<ProviderFact>, ProviderError>> + Send + 'a>>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderRequest {
    identifiers: Vec<String>,
    fields: Vec<ProviderField>,
}

impl ProviderRequest {
    pub fn identifiers(&self) -> &[String] { &self.identifiers }
    pub fn fields(&self) -> &[ProviderField] { &self.fields }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderFact {
    identifier: String,
    fields: Vec<(ProviderField, Arc<str>)>,
}

impl ProviderFact {
    pub fn decode(bytes: &[u8]) -> Result<Self, ProviderError> {
        if bytes.len() > MAX_PROVIDER_FACT_BYTES || bytes.len() < 66 || bytes.first() != Some(&1) {
            return Err(ProviderError::InvalidWire);
        }
        let identifier_bytes = bytes.get(1..65).ok_or(ProviderError::InvalidWire)?;
        if !identifier_bytes.iter().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(byte)) {
            return Err(ProviderError::InvalidWire);
        }
        let mut identifier = String::new();
        identifier.try_reserve_exact(64).map_err(|_| ProviderError::InvalidWire)?;
        identifier.push_str(std::str::from_utf8(identifier_bytes).map_err(|_| ProviderError::InvalidWire)?);
        let field_count = usize::from(*bytes.get(65).ok_or(ProviderError::InvalidWire)?);
        if field_count > MAX_PROVIDER_FIELDS { return Err(ProviderError::InvalidWire); }
        let mut fields = Vec::new();
        fields.try_reserve_exact(field_count).map_err(|_| ProviderError::InvalidWire)?;
        let mut cursor = 66usize;
        for _ in 0..field_count {
            let code = *bytes.get(cursor).ok_or(ProviderError::InvalidWire)?;
            cursor = cursor.checked_add(1).ok_or(ProviderError::InvalidWire)?;
            let field = decode_field(code).ok_or(ProviderError::InvalidWire)?;
            let length_end = cursor.checked_add(2).ok_or(ProviderError::InvalidWire)?;
            let length_bytes = bytes.get(cursor..length_end).ok_or(ProviderError::InvalidWire)?;
            let length_array = <[u8; 2]>::try_from(length_bytes).map_err(|_| ProviderError::InvalidWire)?;
            let value_length = usize::from(u16::from_le_bytes(length_array));
            if value_length > MAX_PROVIDER_VALUE_BYTES || value_length > field_value_limit(field) {
                return Err(ProviderError::InvalidWire);
            }
            cursor = length_end;
            let value_end = cursor.checked_add(value_length).ok_or(ProviderError::InvalidWire)?;
            let value_bytes = bytes.get(cursor..value_end).ok_or(ProviderError::InvalidWire)?;
            let value_text = std::str::from_utf8(value_bytes).map_err(|_| ProviderError::InvalidWire)?;
            let mut value = String::new();
            value.try_reserve_exact(value_length).map_err(|_| ProviderError::InvalidWire)?;
            value.push_str(value_text);
            fields.push((field, Arc::<str>::from(value)));
            cursor = value_end;
        }
        if cursor != bytes.len() { return Err(ProviderError::InvalidWire); }
        Self::from_minimized(identifier, fields).map_err(|_| ProviderError::InvalidWire)
    }

    pub fn from_minimized(
        identifier: String,
        fields: Vec<(ProviderField, Arc<str>)>,
    ) -> Result<Self, ProviderError> {
        if identifier.len() != 64 || !identifier.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
            || fields.len() > MAX_PROVIDER_FIELDS
            || fields.iter().any(|(field, value)| {
                value.len() > field_value_limit(*field) || value.chars().any(char::is_control)
            })
            || fields.iter().enumerate().any(|(index, (field, _))| {
                fields.get(..index).is_some_and(|prior| prior.iter().any(|(prior_field, _)| prior_field == field))
            }) {
            return Err(ProviderError::ResponseScope);
        }
        Ok(Self { identifier, fields })
    }

    pub fn identifier(&self) -> &str { &self.identifier }
    pub fn fields(&self) -> &[(ProviderField, Arc<str>)] { &self.fields }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ProviderError {
    #[error("provider operation requires consent bound to this query")]
    InvalidConsent,
    #[error("provider identifier set exceeds its budget or is malformed")]
    IdentifierLimit,
    #[error("provider adapter is unavailable")]
    Unavailable,
    #[error("provider response did not match minimized request scope")]
    ResponseScope,
    #[error("provider response wire encoding is malformed or exceeds its bounds")]
    InvalidWire,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProviderOutcome {
    NotRequested,
    ConsentWithheld,
    Complete(Vec<ProviderFact>),
    Partial(Vec<ProviderFact>),
    SkippedIncompleteLocalQuery,
    Offline,
    Cancelled,
    Failed(ProviderError),
}

pub(super) async fn run_provider(
    identifiers: Option<&[String]>,
    fields: &[ProviderField],
    consent: Option<&ProviderConsent>,
    plan_hash: &[u8; 32],
    pinned: &PinnedRevision,
    adapter: Option<&mut dyn ProviderAdapter>,
    cancel: &tokio_util::sync::CancellationToken,
) -> ProviderOutcome {
    let Some(identifiers) = identifiers else {
        return ProviderOutcome::Failed(ProviderError::IdentifierLimit);
    };
    let Some(consent) = consent else {
        return ProviderOutcome::ConsentWithheld;
    };
    if !consent.matches(plan_hash, pinned, fields) {
        return ProviderOutcome::Failed(ProviderError::InvalidConsent);
    }
    if cancel.is_cancelled() { return ProviderOutcome::Cancelled; }
    let request = match minimized_request(identifiers, fields, plan_hash, &consent.minimization_key.0) {
        Ok(request) => request,
        Err(error) => return ProviderOutcome::Failed(error),
    };
    let Some(adapter) = adapter else { return ProviderOutcome::Offline; };
    if cancel.is_cancelled() { return ProviderOutcome::Cancelled; }
    let response = tokio::select! {
        _ = cancel.cancelled() => return ProviderOutcome::Cancelled,
        response = adapter.fetch_minimized(&request) => response,
    };
    match response {
        Ok(facts) if response_is_scoped(&facts, &request) && facts.len() == request.identifiers.len() => {
            ProviderOutcome::Complete(facts)
        }
        Ok(facts) if response_is_scoped(&facts, &request) => ProviderOutcome::Partial(facts),
        Ok(_) => ProviderOutcome::Failed(ProviderError::ResponseScope),
        Err(ProviderError::Unavailable) => ProviderOutcome::Offline,
        Err(error) => ProviderOutcome::Failed(error),
    }
}

fn minimized_request(
    identifiers: &[String],
    fields: &[ProviderField],
    plan_hash: &[u8; 32],
    minimization_key: &[u8; 32],
) -> Result<ProviderRequest, ProviderError> {
    if identifiers.len() > MAX_PROVIDER_IDENTIFIERS || fields.len() > MAX_PROVIDER_FIELDS {
        return Err(ProviderError::IdentifierLimit);
    }
    if identifiers.iter().any(|identifier| identifier.is_empty() || identifier.len() > MAX_IDENTIFIER_BYTES
        || identifier.chars().any(char::is_control)) {
        return Err(ProviderError::IdentifierLimit);
    }
    if fields.iter().enumerate().any(|(index, field)| fields.get(..index).is_some_and(|prior| prior.contains(field))) {
        return Err(ProviderError::InvalidConsent);
    }
    let mut minimized = Vec::new();
    minimized.try_reserve_exact(identifiers.len()).map_err(|_| ProviderError::IdentifierLimit)?;
    for identifier in identifiers {
        let digest = minimized_identifier(identifier, plan_hash, minimization_key)?;
        minimized.push(encode_digest(digest)?);
    }
    let mut approved_fields = Vec::new();
    approved_fields.try_reserve_exact(fields.len()).map_err(|_| ProviderError::IdentifierLimit)?;
    approved_fields.extend_from_slice(fields);
    Ok(ProviderRequest { identifiers: minimized, fields: approved_fields })
}
fn minimized_identifier(
    identifier: &str,
    plan_hash: &[u8; 32],
    key: &[u8; 32],
) -> Result<[u8; 32], ProviderError> {
    let identifier_length = u64::try_from(identifier.len()).map_err(|_| ProviderError::IdentifierLimit)?;
    let length_bytes = identifier_length.to_le_bytes();
    Ok(hmac_sha256(
        key,
        &[
            b"aws-inventory-v2:aiq11:provider-id:v2",
            plan_hash,
            &length_bytes,
            identifier.as_bytes(),
        ],
    ))
}

fn hmac_sha256(key: &[u8], parts: &[&[u8]]) -> [u8; 32] {
    let mut normalized_key = [0; 64];
    if key.len() > normalized_key.len() {
        let digest = Sha256::digest(key);
        if let Some(slot) = normalized_key.get_mut(..digest.len()) {
            slot.copy_from_slice(&digest);
        }
    } else if let Some(slot) = normalized_key.get_mut(..key.len()) {
        slot.copy_from_slice(key);
    }
    let mut inner_pad = [0x36; 64];
    let mut outer_pad = [0x5c; 64];
    for (slot, byte) in inner_pad.iter_mut().zip(normalized_key) { *slot ^= byte; }
    for (slot, byte) in outer_pad.iter_mut().zip(normalized_key) { *slot ^= byte; }
    let mut inner = Sha256::new();
    inner.update(inner_pad.as_slice());
    for part in parts { inner.update(part); }
    let inner_digest = inner.finalize();
    let mut outer = Sha256::new();
    outer.update(outer_pad.as_slice());
    outer.update(inner_digest);
    outer.finalize().into()
}

fn encode_digest(digest: [u8; 32]) -> Result<String, ProviderError> {
    let mut id = String::new();
    id.try_reserve_exact(64).map_err(|_| ProviderError::IdentifierLimit)?;
    for byte in digest {
        write!(&mut id, "{byte:02x}").map_err(|_| ProviderError::IdentifierLimit)?;
    }
    Ok(id)
}
const fn field_value_limit(field: ProviderField) -> usize {
    match field {
        ProviderField::Region => 64,
        ProviderField::InstanceType => MAX_PROVIDER_VALUE_BYTES,
        ProviderField::Engine => MAX_PROVIDER_VALUE_BYTES,
        ProviderField::Status => 64,
    }
}

fn decode_field(code: u8) -> Option<ProviderField> {
    match code {
        1 => Some(ProviderField::Region),
        2 => Some(ProviderField::InstanceType),
        3 => Some(ProviderField::Engine),
        4 => Some(ProviderField::Status),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{hmac_sha256, minimized_request, ProviderError, ProviderField, ProviderMinimizationKey, MAX_PROVIDER_IDENTIFIERS};

    #[test]
    fn provider_identifier_budget_is_inclusive() -> Result<(), ProviderError> {
        let identifiers = vec![String::from("resource"); MAX_PROVIDER_IDENTIFIERS];
        let fields = [ProviderField::Region];
        let request = minimized_request(&identifiers, &fields, &[7; 32], &[9; 32])?;
        assert_eq!(request.identifiers().len(), MAX_PROVIDER_IDENTIFIERS);
        let mut excess = identifiers;
        excess.push(String::from("over-limit"));
        assert_eq!(minimized_request(&excess, &fields, &[7; 32], &[9; 32]), Err(ProviderError::IdentifierLimit));
        Ok(())
    }

    #[test]
    fn provider_identifiers_are_keyed_and_plan_scoped() -> Result<(), ProviderError> {
        let identifiers = [String::from("resource-1")];
        let fields = [ProviderField::Region];
        let first = minimized_request(&identifiers, &fields, &[7; 32], &[9; 32])?;
        let other_key = minimized_request(&identifiers, &fields, &[7; 32], &[10; 32])?;
        let other_plan = minimized_request(&identifiers, &fields, &[8; 32], &[9; 32])?;
        let first_id = first.identifiers().first().ok_or(ProviderError::IdentifierLimit)?;
        let other_key_id = other_key.identifiers().first().ok_or(ProviderError::IdentifierLimit)?;
        let other_plan_id = other_plan.identifiers().first().ok_or(ProviderError::IdentifierLimit)?;
        assert_eq!(first_id.len(), 64);
        assert_ne!(first_id, "resource-1");
        assert_ne!(first_id, other_key_id);
        assert_ne!(first_id, other_plan_id);
        Ok(())
    }

    #[test]
    fn provider_minimization_key_debug_is_redacted() {
        assert_eq!(format!("{:?}", ProviderMinimizationKey([9; 32])), "ProviderMinimizationKey([REDACTED])");
    }

    #[test]
    fn hmac_matches_rfc_4231_case_two() {
        let digest = hmac_sha256(b"Jefe", &[b"what do ya want for nothing?"]);
        assert_eq!(digest, [
            0x5b, 0xdc, 0xc1, 0x46, 0xbf, 0x60, 0x75, 0x4e,
            0x6a, 0x04, 0x24, 0x26, 0x08, 0x95, 0x75, 0xc7,
            0x5a, 0x00, 0x3f, 0x08, 0x9d, 0x27, 0x39, 0x83,
            0x9d, 0xec, 0x58, 0xb9, 0x64, 0xec, 0x38, 0x43,
        ]);
    }
}

fn response_is_scoped(facts: &[ProviderFact], request: &ProviderRequest) -> bool {
    if facts.len() > request.identifiers.len() {
        return false;
    }
    let mut requested = HashSet::new();
    let mut seen = HashSet::new();
    if requested.try_reserve(request.identifiers.len()).is_err()
        || seen.try_reserve(facts.len()).is_err() {
        return false;
    }
    requested.extend(request.identifiers.iter().map(String::as_str));
    facts.iter().all(|fact| {
        requested.contains(fact.identifier.as_str())
            && seen.insert(fact.identifier.as_str())
            && fact.fields.len() == request.fields.len()
            && fact.fields.iter().all(|(field, _)| request.fields.contains(field))
    })
}
