use minicbor::{Decoder, Encoder};
use thiserror::Error;

#[path = "s06/decision.rs"]
mod decision;
pub use decision::ParentLink;

pub const MAX_RESOURCE_COUNT: u32 = 16_384;
pub const MAX_SCOPES: usize = 64;
pub const MAX_SCOPE_MEMBERS: usize = 256;
pub const MAX_PARENT_LINKS: usize = 4_096;
pub const MAX_AUTHORITY_PREFIXES: usize = 64;
pub const MAX_PREFIX_BYTES: usize = 128;
pub const MAX_SWEEP_IDS: usize = 64;
pub const MAX_RETIREMENT_MEMBERS: usize = 16_384;
pub const MAX_AUTHORITY_BYTES: usize = 1_048_576;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum RecordOutcome {
    Complete = 0,
    Partial = 1,
    Inaccessible = 2,
    Unsupported = 3,
    Failed = 4,
    Unobserved = 5,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuthorityScope {
    pub outcome: RecordOutcome,
    pub members: Vec<u32>,
    pub selected_prefixes: Vec<String>,
    pub generation: u64,
    pub authority_generation: u64,
    pub observed_sweep_ids: Vec<[u8; 16]>,
    pub completed_sweep_ids: Vec<[u8; 16]>,
    pub missing_complete: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuthoritySnapshot {
    pub resource_count: u32,
    pub scopes: Vec<AuthorityScope>,
    pub parent_links: Vec<ParentLink>,
    pub retirement_members: Vec<u32>,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum AuthorityCodecError {
    #[error("invalid authority snapshot: {0}")]
    Invalid(&'static str),
    #[error("malformed authority CBOR")]
    Cbor,
    #[error("authority CBOR has trailing bytes")]
    TrailingBytes,
}

impl From<minicbor::decode::Error> for AuthorityCodecError {
    fn from(_: minicbor::decode::Error) -> Self {
        Self::Cbor
    }
}

impl AuthoritySnapshot {
    pub fn validate(&self) -> Result<(), AuthorityCodecError> {
        if self.resource_count > MAX_RESOURCE_COUNT {
            return Err(AuthorityCodecError::Invalid("resource count exceeds limit"));
        }
        if self.scopes.len() > MAX_SCOPES {
            return Err(AuthorityCodecError::Invalid("scope count exceeds limit"));
        }
        if self.parent_links.len() > MAX_PARENT_LINKS {
            return Err(AuthorityCodecError::Invalid(
                "parent link count exceeds limit",
            ));
        }
        if self.retirement_members.len() > MAX_RETIREMENT_MEMBERS {
            return Err(AuthorityCodecError::Invalid(
                "retirement evidence exceeds limit",
            ));
        }
        let scope_count = u32::try_from(self.scopes.len())
            .map_err(|_| AuthorityCodecError::Invalid("scope count exceeds index range"))?;
        if self.parent_links.iter().any(|link| {
            let (_, _, valid) = decision::checked_scope_link_indices(
                link.parent_scope,
                link.child_scope,
                scope_count,
            );
            !valid
        }) {
            return Err(AuthorityCodecError::Invalid(
                "parent link scope index out of range",
            ));
        }
        if self.scopes.iter().any(|scope| {
            scope.members.len() > MAX_SCOPE_MEMBERS
                || scope.selected_prefixes.len() > MAX_AUTHORITY_PREFIXES
                || scope.observed_sweep_ids.len() > MAX_SWEEP_IDS
                || scope.completed_sweep_ids.len() > MAX_SWEEP_IDS
                || scope
                    .members
                    .iter()
                    .any(|index| !decision::resource_index_valid(*index, self.resource_count))
                || scope
                    .selected_prefixes
                    .iter()
                    .any(|prefix| prefix.len() > MAX_PREFIX_BYTES || !prefix.is_ascii())
                || scope
                    .completed_sweep_ids
                    .iter()
                    .any(|id| !scope.observed_sweep_ids.contains(id))
        }) {
            return Err(AuthorityCodecError::Invalid("invalid scope evidence"));
        }
        if self
            .retirement_members
            .iter()
            .any(|index| !decision::resource_index_valid(*index, self.resource_count))
        {
            return Err(AuthorityCodecError::Invalid(
                "retirement resource index out of range",
            ));
        }
        Ok(())
    }

    pub fn encode(&self) -> Result<Vec<u8>, AuthorityCodecError> {
        self.validate()?;
        let scope_count = u32::try_from(self.scopes.len())
            .map_err(|_| AuthorityCodecError::Invalid("scope count exceeds index range"))?;
        let mut encoder = Encoder::new(Vec::new());
        encoder.array(5).map_err(encode_error)?;
        encoder.u8(1).map_err(encode_error)?;
        encoder.u32(self.resource_count).map_err(encode_error)?;
        encode_array(&mut encoder, self.scopes.len())?;
        self.scopes
            .iter()
            .try_for_each(|scope| encode_scope(&mut encoder, scope))?;
        encode_array(&mut encoder, self.parent_links.len())?;
        self.parent_links.iter().try_for_each(|link| {
            let (parent_scope, child_scope, _) = decision::checked_scope_link_indices(
                link.parent_scope,
                link.child_scope,
                scope_count,
            );
            encoder.array(2).map_err(encode_error)?;
            encoder.u32(parent_scope).map_err(encode_error)?;
            encoder.u32(child_scope).map_err(encode_error)?;
            Ok::<(), AuthorityCodecError>(())
        })?;
        encode_array(&mut encoder, self.retirement_members.len())?;
        self.retirement_members
            .iter()
            .try_for_each(|member| encoder.u32(*member).map(|_| ()).map_err(encode_error))?;
        let bytes = encoder.into_writer();
        if bytes.len() > MAX_AUTHORITY_BYTES {
            return Err(AuthorityCodecError::Invalid("encoded bytes exceed limit"));
        }
        Ok(bytes)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, AuthorityCodecError> {
        if bytes.len() > MAX_AUTHORITY_BYTES {
            return Err(AuthorityCodecError::Invalid("encoded bytes exceed limit"));
        }
        let mut decoder = Decoder::new(bytes);
        read_array(&mut decoder, 5)?;
        if decoder.u8()? != 1 {
            return Err(AuthorityCodecError::Invalid("unsupported version"));
        }
        let resource_count = decoder.u32()?;
        let scope_count = read_count(&mut decoder, MAX_SCOPES)?;
        let scopes = (0..scope_count)
            .map(|_| decode_scope(&mut decoder))
            .collect::<Result<Vec<_>, _>>()?;
        let scope_count_index = u32::try_from(scope_count)
            .map_err(|_| AuthorityCodecError::Invalid("scope count exceeds index range"))?;
        let link_count = read_count(&mut decoder, MAX_PARENT_LINKS)?;
        let parent_links = (0..link_count)
            .map(|_| decode_parent_link(&mut decoder, scope_count_index))
            .collect::<Result<Vec<_>, AuthorityCodecError>>()?;
        let retirement_count = read_count(&mut decoder, MAX_RETIREMENT_MEMBERS)?;
        let retirement_members = (0..retirement_count)
            .map(|_| decoder.u32().map_err(AuthorityCodecError::from))
            .collect::<Result<Vec<_>, _>>()?;
        if decoder.position() != bytes.len() {
            return Err(AuthorityCodecError::TrailingBytes);
        }
        let snapshot = Self {
            resource_count,
            scopes,
            parent_links,
            retirement_members,
        };
        snapshot.validate()?;
        Ok(snapshot)
    }
}

fn encode_array(encoder: &mut Encoder<Vec<u8>>, count: usize) -> Result<(), AuthorityCodecError> {
    let count = u64::try_from(count)
        .map_err(|_| AuthorityCodecError::Invalid("array count exceeds CBOR limit"))?;
    encoder.array(count).map_err(encode_error)?;
    Ok(())
}

fn outcome_code(outcome: RecordOutcome) -> u8 {
    match outcome {
        RecordOutcome::Complete => 0,
        RecordOutcome::Partial => 1,
        RecordOutcome::Inaccessible => 2,
        RecordOutcome::Unsupported => 3,
        RecordOutcome::Failed => 4,
        RecordOutcome::Unobserved => 5,
    }
}

fn encode_scope(
    encoder: &mut Encoder<Vec<u8>>,
    scope: &AuthorityScope,
) -> Result<(), AuthorityCodecError> {
    encoder.array(8).map_err(encode_error)?;
    encoder
        .u8(outcome_code(scope.outcome))
        .map_err(encode_error)?;
    encode_array(encoder, scope.members.len())?;
    scope
        .members
        .iter()
        .try_for_each(|member| encoder.u32(*member).map(|_| ()).map_err(encode_error))?;
    encode_array(encoder, scope.selected_prefixes.len())?;
    scope.selected_prefixes.iter().try_for_each(|prefix| {
        encoder.str(prefix).map_err(encode_error)?;
        Ok::<(), AuthorityCodecError>(())
    })?;
    encoder.u64(scope.generation).map_err(encode_error)?;
    encoder
        .u64(scope.authority_generation)
        .map_err(encode_error)?;
    encode_sweep_ids(encoder, &scope.observed_sweep_ids)?;
    encode_sweep_ids(encoder, &scope.completed_sweep_ids)?;
    encoder.u32(scope.missing_complete).map_err(encode_error)?;
    Ok(())
}

fn encode_sweep_ids(
    encoder: &mut Encoder<Vec<u8>>,
    ids: &[[u8; 16]],
) -> Result<(), AuthorityCodecError> {
    encode_array(encoder, ids.len())?;
    ids.iter().try_for_each(|id| {
        encoder.bytes(id).map_err(encode_error)?;
        Ok(())
    })
}

fn decode_outcome(code: u8) -> Result<RecordOutcome, AuthorityCodecError> {
    if !decision::outcome_code_valid(code) {
        return Err(AuthorityCodecError::Invalid("unknown record outcome"));
    }
    Ok(match code {
        0 => RecordOutcome::Complete,
        1 => RecordOutcome::Partial,
        2 => RecordOutcome::Inaccessible,
        3 => RecordOutcome::Unsupported,
        4 => RecordOutcome::Failed,
        5 => RecordOutcome::Unobserved,
        _ => return Err(AuthorityCodecError::Invalid("unknown record outcome")),
    })
}

fn decode_outcome_record(decoder: &mut Decoder<'_>) -> Result<RecordOutcome, AuthorityCodecError> {
    decode_outcome(decoder.u8()?)
}

fn decode_parent_link(
    decoder: &mut Decoder<'_>,
    scope_count: u32,
) -> Result<ParentLink, AuthorityCodecError> {
    read_array(decoder, 2)?;
    let parent_scope = decoder.u32()?;
    let child_scope = decoder.u32()?;
    let (parent_scope, child_scope, valid) =
        decision::checked_scope_link_indices(parent_scope, child_scope, scope_count);
    if !valid {
        return Err(AuthorityCodecError::Invalid(
            "parent link scope index out of range",
        ));
    }
    Ok(ParentLink {
        parent_scope,
        child_scope,
    })
}

fn decode_scope(decoder: &mut Decoder<'_>) -> Result<AuthorityScope, AuthorityCodecError> {
    read_array(decoder, 8)?;
    let outcome = decode_outcome_record(decoder)?;
    let member_count = read_count(decoder, MAX_SCOPE_MEMBERS)?;
    let members = (0..member_count)
        .map(|_| decoder.u32().map_err(AuthorityCodecError::from))
        .collect::<Result<Vec<_>, _>>()?;
    let prefix_count = read_count(decoder, MAX_AUTHORITY_PREFIXES)?;
    let selected_prefixes = (0..prefix_count)
        .map(|_| {
            let prefix = decoder.str()?;
            if prefix.len() > MAX_PREFIX_BYTES || !prefix.is_ascii() {
                return Err(AuthorityCodecError::Invalid("invalid authority prefix"));
            }
            Ok(prefix.to_owned())
        })
        .collect::<Result<Vec<_>, AuthorityCodecError>>()?;
    let generation = decoder.u64()?;
    let authority_generation = decoder.u64()?;
    let observed_sweep_ids = decode_sweep_ids(decoder)?;
    let completed_sweep_ids = decode_sweep_ids(decoder)?;
    let missing_complete = decoder.u32()?;
    Ok(AuthorityScope {
        outcome,
        members,
        selected_prefixes,
        generation,
        authority_generation,
        observed_sweep_ids,
        completed_sweep_ids,
        missing_complete,
    })
}

fn decode_sweep_ids(decoder: &mut Decoder<'_>) -> Result<Vec<[u8; 16]>, AuthorityCodecError> {
    let count = read_count(decoder, MAX_SWEEP_IDS)?;
    (0..count)
        .map(|_| {
            let bytes = decoder.bytes()?;
            <[u8; 16]>::try_from(bytes)
                .map_err(|_| AuthorityCodecError::Invalid("sweep ID must be 16 bytes"))
        })
        .collect()
}

fn read_count(decoder: &mut Decoder<'_>, maximum: usize) -> Result<usize, AuthorityCodecError> {
    let count = decoder
        .array()?
        .ok_or(AuthorityCodecError::Invalid("indefinite array"))?;
    let count = usize::try_from(count)
        .map_err(|_| AuthorityCodecError::Invalid("array count exceeds platform limit"))?;
    if count > maximum {
        return Err(AuthorityCodecError::Invalid("array count exceeds limit"));
    }
    Ok(count)
}

fn read_array(decoder: &mut Decoder<'_>, expected: u64) -> Result<(), AuthorityCodecError> {
    match decoder.array()? {
        Some(count) if count == expected => Ok(()),
        _ => Err(AuthorityCodecError::Invalid("unexpected array shape")),
    }
}

fn encode_error(_: minicbor::encode::Error<std::convert::Infallible>) -> AuthorityCodecError {
    AuthorityCodecError::Invalid("CBOR encoding failed")
}

#[cfg(kani)]
mod proofs;
