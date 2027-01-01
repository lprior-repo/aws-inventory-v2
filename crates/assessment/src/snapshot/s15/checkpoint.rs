use super::super::codec::parse_resource_key;
use super::{
    ChildReadiness, MAX_ACCEPTED_PAGES, MAX_CONTINUATION_BYTES, MAX_EXPECTED_CHILDREN,
    MAX_PAGE_RETRIES, Progress, RequestTokenPlan, RequestTokenPlans, SnapshotCheckpoint,
    SnapshotError, SourceObservationKey,
};
use inventory_core::catalog::runtime::TokenType;
use inventory_core::inventory::{AccountId, OperationId, Region, ResourceKey, ScopeKey, ServiceId};
use inventory_core::record::ContentHash;
use minicbor::{Decoder, Encoder, data::Type};
use sha2::{Digest, Sha256};

const VERSION: u8 = 1;
pub const MAX_SNAPSHOT_CHECKPOINT_BYTES: usize = 24 * 1024 * 1024;
const FIELDS: u64 = 10;
const CHILD_FIELDS: u64 = 2;
const SCOPE_FIELDS: u64 = 7;
const RESOURCE_FIELDS: u64 = 4;
const PROGRESS_FIELDS: u64 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SnapshotCheckpointCodecError {
    #[error("snapshot checkpoint exceeds the codec byte bound")]
    Bytes,
    #[error("snapshot checkpoint encoding failed")]
    Encode,
    #[error("snapshot checkpoint is malformed or invalid")]
    InvalidCheckpoint,
    #[error("snapshot checkpoint digest does not match durable storage")]
    DigestMismatch,
    #[error("snapshot checkpoint allocation failed")]
    Allocation,
}

cbor_errors!(SnapshotCheckpointCodecError, InvalidCheckpoint);

impl SnapshotCheckpoint {
    pub fn to_bytes(&self) -> Result<Vec<u8>, SnapshotCheckpointCodecError> {
        self.validate().map_err(codec_validation_error)?;
        let bound = encoded_size_upper_bound(self)?;
        if bound > MAX_SNAPSHOT_CHECKPOINT_BYTES {
            return Err(SnapshotCheckpointCodecError::Bytes);
        }
        let bytes = crate::try_vec_exact(bound, SnapshotCheckpointCodecError::Allocation)?;
        let mut encoder = Encoder::new(bytes);
        encode_fields(self, &mut encoder)?;
        let next_bytes = encoder.into_writer();
        if next_bytes.len() > MAX_SNAPSHOT_CHECKPOINT_BYTES {
            return Err(SnapshotCheckpointCodecError::Bytes);
        }
        Ok(next_bytes)
    }

    pub fn decode(
        bytes: &[u8],
        expected_digest: &[u8; 32],
    ) -> Result<Self, SnapshotCheckpointCodecError> {
        if bytes.len() > MAX_SNAPSHOT_CHECKPOINT_BYTES {
            return Err(SnapshotCheckpointCodecError::Bytes);
        }
        let actual_digest: [u8; 32] = Sha256::digest(bytes).into();
        if &actual_digest != expected_digest {
            return Err(SnapshotCheckpointCodecError::DigestMismatch);
        }
        let mut decoder = Decoder::new(bytes);
        if decoder.array()? != Some(FIELDS) || decoder.u8()? != VERSION {
            return Err(invalid());
        }
        let source = decode_source(&mut decoder)?;
        let children = decode_children(&mut decoder)?;
        let request_tokens = decode_request_tokens(&mut decoder)?;
        let current_cursor = decode_cursor(&mut decoder)?;
        let current_continuation_digest = decode_optional_digest(&mut decoder)?;
        let seen_continuation_digests = decode_history(&mut decoder)?;
        let publication_offered = decoder.bool()?;
        let publication_acknowledged = decoder.bool()?;
        let progress = decode_progress(&mut decoder)?;
        if decoder.position() != bytes.len() {
            return Err(invalid());
        }
        let checkpoint = Self {
            source,
            children,
            request_tokens,
            current_cursor,
            current_continuation_digest,
            seen_continuation_digests,
            publication_offered,
            publication_acknowledged,
            progress,
        };
        let canonical_bytes = checkpoint.to_bytes()?;
        if canonical_bytes.as_slice() != bytes {
            return Err(invalid());
        }
        Ok(checkpoint)
    }
}

fn codec_validation_error(error: SnapshotError) -> SnapshotCheckpointCodecError {
    match error {
        SnapshotError::Allocation => SnapshotCheckpointCodecError::Allocation,
        _ => SnapshotCheckpointCodecError::InvalidCheckpoint,
    }
}

fn invalid() -> SnapshotCheckpointCodecError {
    SnapshotCheckpointCodecError::InvalidCheckpoint
}

fn encode_fields(
    checkpoint: &SnapshotCheckpoint,
    encoder: &mut Encoder<Vec<u8>>,
) -> Result<(), SnapshotCheckpointCodecError> {
    encoder.array(FIELDS)?.u8(VERSION)?;
    encode_source(encoder, &checkpoint.source)?;
    encode_children(encoder, &checkpoint.children)?;
    encode_request_tokens(encoder, checkpoint.request_tokens)?;
    encoder.bytes(&checkpoint.current_cursor)?;
    encode_optional_digest(encoder, checkpoint.current_continuation_digest)?;
    encoder.array(array_len(checkpoint.seen_continuation_digests.len())?)?;
    for digest in &checkpoint.seen_continuation_digests {
        encoder.bytes(digest)?;
    }
    encoder
        .bool(checkpoint.publication_offered)?
        .bool(checkpoint.publication_acknowledged)?
        .array(PROGRESS_FIELDS)?
        .u64(u64::try_from(checkpoint.progress.accepted_pages).map_err(|_| invalid())?)?
        .u8(checkpoint.progress.retries_remaining)?
        .bool(checkpoint.progress.terminal)?
        .bool(checkpoint.progress.blocked)?;
    Ok(())
}

fn encode_source(
    encoder: &mut Encoder<Vec<u8>>,
    source: &SourceObservationKey,
) -> Result<(), SnapshotCheckpointCodecError> {
    encoder.array(2)?;
    encode_resource(encoder, &source.resource)?;
    encoder.bytes(source.content_hash.as_bytes())?;
    Ok(())
}

fn encode_resource(
    encoder: &mut Encoder<Vec<u8>>,
    resource: &ResourceKey,
) -> Result<(), SnapshotCheckpointCodecError> {
    encoder
        .array(RESOURCE_FIELDS)?
        .str(resource.account.as_str())?
        .str(resource.region.as_str())?
        .str(resource.kind.as_str())?
        .str(resource.id.as_str())?;
    Ok(())
}

fn encode_children(
    encoder: &mut Encoder<Vec<u8>>,
    children: &[super::ChildState],
) -> Result<(), SnapshotCheckpointCodecError> {
    encoder.array(array_len(children.len())?)?;
    for child in children {
        encoder.array(CHILD_FIELDS)?;
        encode_scope(encoder, &child.key)?;
        encoder.u8(readiness_code(child.readiness))?;
    }
    Ok(())
}

fn encode_scope(
    encoder: &mut Encoder<Vec<u8>>,
    scope: &ScopeKey,
) -> Result<(), SnapshotCheckpointCodecError> {
    encoder
        .array(SCOPE_FIELDS)?
        .str(scope.account().as_str())?
        .str(scope.region().as_str())?
        .str(scope.service().as_str())?
        .str(scope.operation().as_str())?;
    match scope.parent() {
        Some(parent) => encode_resource(encoder, parent)?,
        None => {
            encoder.null()?;
        }
    }
    match scope.branch() {
        Some(branch) => {
            encoder.str(branch)?;
        }
        None => {
            encoder.null()?;
        }
    }
    match scope.context() {
        Some(context) => {
            encoder.bytes(context.as_bytes())?;
        }
        None => {
            encoder.null()?;
        }
    }
    Ok(())
}

fn encode_request_tokens(
    encoder: &mut Encoder<Vec<u8>>,
    tokens: Option<RequestTokenPlans>,
) -> Result<(), SnapshotCheckpointCodecError> {
    let Some(present_tokens) = tokens else {
        encoder.null()?;
        return Ok(());
    };
    encoder.array(array_len(present_tokens.len)?)?;
    for token in present_tokens.entries.iter().flatten() {
        encoder.array(3)?.array(array_len(token.path_len)?)?;
        for field in token.path.iter().flatten() {
            encoder.u32(field.value())?;
        }
        encoder
            .u8(token_type_code(token.value_type))?
            .bool(token.optional)?;
    }
    Ok(())
}

fn encode_optional_digest(
    encoder: &mut Encoder<Vec<u8>>,
    digest: Option<[u8; 32]>,
) -> Result<(), SnapshotCheckpointCodecError> {
    match digest {
        Some(value) => {
            encoder.bytes(&value)?;
        }
        None => {
            encoder.null()?;
        }
    }
    Ok(())
}

fn decode_source(
    decoder: &mut Decoder<'_>,
) -> Result<SourceObservationKey, SnapshotCheckpointCodecError> {
    read_array(decoder, 2)?;
    let resource = decode_resource(decoder)?;
    let hash = decode_digest(decoder)?;
    Ok(SourceObservationKey {
        resource,
        content_hash: ContentHash::from_bytes(hash),
    })
}

fn decode_resource(decoder: &mut Decoder<'_>) -> Result<ResourceKey, SnapshotCheckpointCodecError> {
    read_array(decoder, RESOURCE_FIELDS)?;
    let account = decoder.str()?;
    let region = decoder.str()?;
    let kind = decoder.str()?;
    let id = decoder.str()?;
    parse_resource_key(account, region, kind, id).ok_or_else(invalid)
}

fn decode_children(
    decoder: &mut Decoder<'_>,
) -> Result<Vec<super::ChildState>, SnapshotCheckpointCodecError> {
    let count = read_count(decoder, MAX_EXPECTED_CHILDREN)?;
    let mut children = crate::try_vec_exact(count, SnapshotCheckpointCodecError::Allocation)?;
    for _ in 0..count {
        read_array(decoder, CHILD_FIELDS)?;
        let key = decode_scope(decoder)?;
        let readiness = readiness_from_code(decoder.u8()?)?;
        children.push(super::ChildState { key, readiness });
    }
    Ok(children)
}

fn decode_scope(decoder: &mut Decoder<'_>) -> Result<ScopeKey, SnapshotCheckpointCodecError> {
    read_array(decoder, SCOPE_FIELDS)?;
    let account = AccountId::parse(decoder.str()?).map_err(|_| invalid())?;
    let region = Region::parse(decoder.str()?).map_err(|_| invalid())?;
    let service = ServiceId::parse(decoder.str()?).map_err(|_| invalid())?;
    let operation = OperationId::parse(decoder.str()?).map_err(|_| invalid())?;
    let parent = decode_optional_resource(decoder)?;
    let branch = decode_optional_text(decoder)?;
    let context = decode_optional_digest(decoder)?;
    let mut scope =
        ScopeKey::new(account, region, service, operation, parent).map_err(|_| invalid())?;
    if let Some(present_branch) = branch {
        scope = scope.with_branch(present_branch).map_err(|_| invalid())?;
    }
    if let Some(present_context) = context {
        scope = scope.with_context(ContentHash::from_bytes(present_context));
    }
    Ok(scope)
}

fn decode_optional_resource(
    decoder: &mut Decoder<'_>,
) -> Result<Option<ResourceKey>, SnapshotCheckpointCodecError> {
    if decoder.datatype()? == Type::Null {
        decoder.null()?;
        Ok(None)
    } else {
        decode_resource(decoder).map(Some)
    }
}

fn decode_optional_text(
    decoder: &mut Decoder<'_>,
) -> Result<Option<String>, SnapshotCheckpointCodecError> {
    if decoder.datatype()? == Type::Null {
        decoder.null()?;
        return Ok(None);
    }
    let text = decoder.str()?;
    if text.len() > 64 {
        return Err(invalid());
    }
    let mut owned = String::new();
    owned
        .try_reserve_exact(text.len())
        .map_err(|_| SnapshotCheckpointCodecError::Allocation)?;
    owned.push_str(text);
    Ok(Some(owned))
}

fn decode_request_tokens(
    decoder: &mut Decoder<'_>,
) -> Result<Option<RequestTokenPlans>, SnapshotCheckpointCodecError> {
    if decoder.datatype()? == Type::Null {
        decoder.null()?;
        return Ok(None);
    }
    let count = read_count(decoder, 8)?;
    let mut entries = [None; 8];
    for entry in entries.iter_mut().take(count) {
        read_array(decoder, 3)?;
        let path_len = read_count(decoder, 8)?;
        if path_len == 0 {
            return Err(invalid());
        }
        let mut path = [None; 8];
        for field in path.iter_mut().take(path_len) {
            let value = decoder.u32()?;
            *field = Some(inventory_core::record::FieldId::new(value).map_err(|_| invalid())?);
        }
        let value_type = token_type_from_code(decoder.u8()?)?;
        let optional = decoder.bool()?;
        *entry = Some(RequestTokenPlan {
            path,
            path_len,
            value_type,
            optional,
        });
    }
    let tokens = RequestTokenPlans {
        entries,
        len: count,
    };
    let plans = tokens.entries.iter().flatten();
    if (count > 0 && plans.clone().all(|token| token.optional))
        || plans.clone().enumerate().any(|(index, token)| {
            plans.clone().take(index).any(|previous| {
                let common_len = previous.path_len.min(token.path_len);
                previous.path.get(..common_len) == token.path.get(..common_len)
            })
        })
    {
        return Err(invalid());
    }
    Ok(Some(tokens))
}

fn decode_cursor(decoder: &mut Decoder<'_>) -> Result<Vec<u8>, SnapshotCheckpointCodecError> {
    let cursor = decoder.bytes()?;
    if cursor.len() > MAX_CONTINUATION_BYTES {
        return Err(invalid());
    }
    let mut owned = crate::try_vec_exact(cursor.len(), SnapshotCheckpointCodecError::Allocation)?;
    owned.extend_from_slice(cursor);
    Ok(owned)
}

fn decode_optional_digest(
    decoder: &mut Decoder<'_>,
) -> Result<Option<[u8; 32]>, SnapshotCheckpointCodecError> {
    if decoder.datatype()? == Type::Null {
        decoder.null()?;
        return Ok(None);
    }
    decode_digest(decoder).map(Some)
}

fn decode_digest(decoder: &mut Decoder<'_>) -> Result<[u8; 32], SnapshotCheckpointCodecError> {
    decoder.bytes()?.try_into().map_err(|_| invalid())
}

fn decode_history(
    decoder: &mut Decoder<'_>,
) -> Result<Vec<[u8; 32]>, SnapshotCheckpointCodecError> {
    let count = read_count(decoder, MAX_ACCEPTED_PAGES)?;
    let mut history = crate::try_vec_exact(count, SnapshotCheckpointCodecError::Allocation)?;
    for _ in 0..count {
        history.push(decode_digest(decoder)?);
    }
    Ok(history)
}

fn decode_progress(decoder: &mut Decoder<'_>) -> Result<Progress, SnapshotCheckpointCodecError> {
    read_array(decoder, PROGRESS_FIELDS)?;
    let accepted_pages = usize::try_from(decoder.u64()?).map_err(|_| invalid())?;
    let retries_remaining = decoder.u8()?;
    let terminal = decoder.bool()?;
    let blocked = decoder.bool()?;
    if accepted_pages > MAX_ACCEPTED_PAGES || retries_remaining > MAX_PAGE_RETRIES {
        return Err(invalid());
    }
    Ok(Progress {
        accepted_pages,
        retries_remaining,
        terminal,
        blocked,
    })
}

fn read_array(
    decoder: &mut Decoder<'_>,
    expected: u64,
) -> Result<(), SnapshotCheckpointCodecError> {
    if decoder.array()? == Some(expected) {
        Ok(())
    } else {
        Err(invalid())
    }
}

fn read_count(
    decoder: &mut Decoder<'_>,
    maximum: usize,
) -> Result<usize, SnapshotCheckpointCodecError> {
    decoder
        .array()?
        .and_then(|count| usize::try_from(count).ok())
        .filter(|count| *count <= maximum)
        .ok_or_else(invalid)
}

fn readiness_code(readiness: ChildReadiness) -> u8 {
    match readiness {
        ChildReadiness::Pending => 0,
        ChildReadiness::Unknown => 1,
        ChildReadiness::Partial => 2,
        ChildReadiness::Ready => 3,
    }
}

fn readiness_from_code(code: u8) -> Result<ChildReadiness, SnapshotCheckpointCodecError> {
    match code {
        0 => Ok(ChildReadiness::Pending),
        1 => Ok(ChildReadiness::Unknown),
        2 => Ok(ChildReadiness::Partial),
        3 => Ok(ChildReadiness::Ready),
        _ => Err(invalid()),
    }
}

fn token_type_code(value_type: TokenType) -> u8 {
    match value_type {
        TokenType::String => 0,
        TokenType::Integer => 1,
        TokenType::Boolean => 2,
    }
}

fn token_type_from_code(code: u8) -> Result<TokenType, SnapshotCheckpointCodecError> {
    match code {
        0 => Ok(TokenType::String),
        1 => Ok(TokenType::Integer),
        2 => Ok(TokenType::Boolean),
        _ => Err(invalid()),
    }
}

fn array_len(length: usize) -> Result<u64, SnapshotCheckpointCodecError> {
    u64::try_from(length).map_err(|_| invalid())
}

fn add_resource_size(
    total: usize,
    resource: &ResourceKey,
) -> Result<usize, SnapshotCheckpointCodecError> {
    total
        .checked_add(32)
        .and_then(|size| size.checked_add(resource.account.as_str().len()))
        .and_then(|size| size.checked_add(resource.region.as_str().len()))
        .and_then(|size| size.checked_add(resource.kind.as_str().len()))
        .and_then(|size| size.checked_add(resource.id.as_str().len()))
        .ok_or(SnapshotCheckpointCodecError::Bytes)
}
fn encoded_size_upper_bound(
    checkpoint: &SnapshotCheckpoint,
) -> Result<usize, SnapshotCheckpointCodecError> {
    let mut bound = 512usize;
    bound = add_resource_size(bound, &checkpoint.source.resource)?;
    bound = bound
        .checked_add(checkpoint.current_cursor.len())
        .and_then(|size| {
            size.checked_add(checkpoint.seen_continuation_digests.len().checked_mul(34)?)
        })
        .and_then(|size| size.checked_add(checkpoint.request_tokens.map_or(0, |_| 1_024)))
        .ok_or(SnapshotCheckpointCodecError::Bytes)?;
    for child in &checkpoint.children {
        let key = &child.key;
        let parent_size = key
            .parent()
            .map(|parent| add_resource_size(0, parent))
            .transpose()?
            .unwrap_or(0);
        let child_size = 128usize
            .checked_add(key.account().as_str().len())
            .and_then(|size| size.checked_add(key.region().as_str().len()))
            .and_then(|size| size.checked_add(key.service().as_str().len()))
            .and_then(|size| size.checked_add(key.operation().as_str().len()))
            .and_then(|size| size.checked_add(parent_size))
            .and_then(|size| size.checked_add(key.branch().map_or(0, str::len)))
            .and_then(|size| size.checked_add(if key.context().is_some() { 32 } else { 0 }))
            .ok_or(SnapshotCheckpointCodecError::Bytes)?;
        bound = bound
            .checked_add(child_size)
            .ok_or(SnapshotCheckpointCodecError::Bytes)?;
    }
    Ok(bound)
}
