use minicbor::{Decoder, Encoder};
use thiserror::Error;

#[path = "s06/decision.rs"]
mod decision;
pub use decision::ParentLink;
mod rows;
pub use rows::{ResourceScope, ScopeMember, SweepEvidence, SweepOutcome};

pub const MAX_RESOURCE_COUNT: u32 = 16_384;
pub const MAX_SCOPES: usize = 64;
pub const MAX_SCOPE_MEMBERS: usize = 256;
pub const MAX_SCOPE_SWEEPS: usize = 16_384;
pub const MAX_PARENT_LINKS: usize = 4_096;
pub const MAX_AUTHORITY_PREFIXES: usize = 64;
pub const MAX_PREFIX_BYTES: usize = 128;
pub const MAX_SCOPE_BYTES: usize = 16_384;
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
pub struct AuthorityScope<'a> {
    pub key: &'a [u8],
    pub sweeps: Vec<SweepOutcome<'a>>,
    pub members: Vec<ScopeMember<'a>>,
    pub retired_members: Vec<ScopeMember<'a>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuthoritySnapshot<'a> {
    pub resource_count: u32,
    pub scopes: Vec<AuthorityScope<'a>>,
    pub parent_links: Vec<ParentLink>,
    pub retirement_members: Vec<ResourceScope<'a>>,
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

struct AuthorityWriter(Vec<u8>);

impl minicbor::encode::Write for AuthorityWriter {
    type Error = AuthorityCodecError;

    fn write_all(&mut self, bytes: &[u8]) -> Result<(), Self::Error> {
        if bytes.len() > MAX_AUTHORITY_BYTES.saturating_sub(self.0.len()) {
            return Err(AuthorityCodecError::Invalid("encoded bytes exceed limit"));
        }
        self.0
            .try_reserve(bytes.len())
            .map_err(|_| AuthorityCodecError::Invalid("CBOR allocation failed"))?;
        self.0.extend_from_slice(bytes);
        Ok(())
    }
}

impl<'a> AuthoritySnapshot<'a> {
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
        if self.scopes.iter().any(|scope| {
            scope.sweeps.is_empty()
                || scope.sweeps.len() > MAX_SCOPE_SWEEPS
                || scope.key.len() > MAX_SCOPE_BYTES
                || scope
                    .sweeps
                    .iter()
                    .any(|sweep| sweep.selected_prefixes.len() > MAX_AUTHORITY_PREFIXES)
                || scope.members.len() > MAX_SCOPE_MEMBERS
                || scope.retired_members.len() > MAX_SCOPE_MEMBERS
        }) {
            return Err(AuthorityCodecError::Invalid("scope evidence exceeds limit"));
        }
        self.preflight_remaining_size(self.preflight_scope_and_sweep_size()?)?;

        let scope_count = u32::try_from(self.scopes.len())
            .map_err(|_| AuthorityCodecError::Invalid("scope count exceeds index range"))?;
        const { assert!(MAX_SCOPES <= 64) };
        let mut children = [0u64; MAX_SCOPES];
        for link in &self.parent_links {
            let invalid = AuthorityCodecError::Invalid("parent link scope index out of range");
            let Some((parent, child)) = decision::parent_link_wire(*link, scope_count) else {
                return Err(invalid);
            };
            let Some(mask) = usize::try_from(parent)
                .ok()
                .and_then(|i| children.get_mut(i))
            else {
                return Err(invalid);
            };
            *mask |= 1u64.checked_shl(child).ok_or(invalid)?;
        }
        let indices = self.validate_scope_evidence(scope_count, &children)?;
        let mut inherited = None;
        for row in &self.retirement_members {
            let invalid = AuthorityCodecError::Invalid("invalid resource scope evidence");
            let Some(index) = usize::try_from(row.scope).ok().and_then(|i| indices.get(i)) else {
                return Err(invalid);
            };
            if row.valid(scope_count, self.resource_count, index) {
                continue;
            }
            if !decision::resource_index_valid(row.resource, self.resource_count) {
                return Err(invalid);
            }
            let memberships = match &inherited {
                Some(memberships) => memberships,
                None => inherited.insert(rows::RetirementIndex::new(self, &children)?),
            };
            if !memberships.permits(row, index, &indices) {
                return Err(invalid);
            }
        }
        unique(
            self.retirement_members
                .iter()
                .map(|row| (row.scope, row.resource)),
        )
    }

    fn validate_scope_evidence(
        &self,
        scope_count: u32,
        children: &[u64; MAX_SCOPES],
    ) -> Result<Vec<rows::SweepIndex<'_>>, AuthorityCodecError> {
        let mut indices = Vec::new();
        indices
            .try_reserve_exact(self.scopes.len())
            .map_err(|_| AuthorityCodecError::Invalid("index allocation failed"))?;
        for (scope, linked) in self.scopes.iter().zip(children) {
            if !persisted_scope_key_valid(scope.key)
                || scope.sweeps.iter().any(|sweep| !sweep.valid())
            {
                return Err(AuthorityCodecError::Invalid("invalid scope evidence"));
            }
            let index = rows::SweepIndex::new(&scope.sweeps)?;
            if scope
                .members
                .iter()
                .any(|row| !row.valid(scope_count, &index))
            {
                return Err(AuthorityCodecError::Invalid("invalid scope evidence"));
            }
            if scope.retired_members.iter().any(|member| {
                member.evidence.missing_complete != 2
                    || !member.valid(scope_count, &index)
                    || linked
                        .checked_shr(member.child_scope)
                        .is_none_or(|bits| bits & 1 == 0)
            }) {
                return Err(AuthorityCodecError::Invalid("invalid drained membership"));
            }
            unique(scope.retired_members.iter().map(|member| {
                (
                    member.child_scope,
                    member.member_id,
                    member.evidence.completed_sweeps.last(),
                )
            }))?;
            indices.push(index);
            unique(
                scope
                    .members
                    .iter()
                    .map(|row| (row.child_scope, row.member_id)),
            )?;
        }
        unique(self.scopes.iter().map(|scope| scope.key))?;
        Ok(indices)
    }

    fn preflight_scope_and_sweep_size(&self) -> Result<usize, AuthorityCodecError> {
        let mut size = cbor_array_size(5)?;
        size = checked_size_add(size, cbor_uint_size(4))?;
        size = checked_size_add(size, cbor_uint_size(u64::from(self.resource_count)))?;
        size = checked_size_add(size, cbor_array_size(self.scopes.len())?)?;
        for scope in &self.scopes {
            size = checked_size_add(size, cbor_array_size(4)?)?;
            size = checked_size_add(size, cbor_bytes_size(scope.key.len())?)?;
            size = checked_size_add(size, cbor_array_size(scope.sweeps.len())?)?;
            for sweep in &scope.sweeps {
                size = checked_size_add(size, cbor_array_size(6)?)?;
                size = checked_size_add(size, cbor_text_size(sweep.sweep_id.len())?)?;
                size =
                    checked_size_add(size, cbor_uint_size(u64::from(outcome_code(sweep.outcome))))?;
                size = checked_size_add(size, 1)?;
                size = checked_size_add(size, cbor_array_size(sweep.selected_prefixes.len())?)?;
                for prefix in &sweep.selected_prefixes {
                    size = checked_size_add(size, cbor_text_size(prefix.len())?)?;
                }
                size = checked_size_add(size, cbor_uint_size(sweep.generation))?;
                size = checked_size_add(size, cbor_uint_size(sweep.authority_generation))?;
            }
        }
        Ok(size)
    }

    fn preflight_remaining_size(&self, mut size: usize) -> Result<(), AuthorityCodecError> {
        for scope in &self.scopes {
            size = checked_size_add(size, cbor_array_size(scope.members.len())?)?;
            size = checked_size_add(size, cbor_array_size(scope.retired_members.len())?)?;
            for member in scope.members.iter().chain(&scope.retired_members) {
                size = checked_size_add(size, cbor_array_size(5)?)?;
                size = checked_size_add(size, cbor_uint_size(u64::from(member.child_scope)))?;
                size = checked_size_add(size, cbor_text_size(member.member_id.len())?)?;
                size = checked_size_add(size, evidence_wire_size(&member.evidence)?)?;
            }
        }
        size = checked_size_add(size, cbor_array_size(self.parent_links.len())?)?;
        for link in &self.parent_links {
            size = checked_size_add(size, cbor_array_size(2)?)?;
            size = checked_size_add(size, cbor_uint_size(u64::from(link.parent_scope)))?;
            size = checked_size_add(size, cbor_uint_size(u64::from(link.child_scope)))?;
        }
        size = checked_size_add(size, cbor_array_size(self.retirement_members.len())?)?;
        for row in &self.retirement_members {
            size = checked_size_add(size, cbor_array_size(6)?)?;
            size = checked_size_add(size, cbor_uint_size(u64::from(row.scope)))?;
            size = checked_size_add(size, cbor_uint_size(u64::from(row.resource)))?;
            size = checked_size_add(size, cbor_int_size(row.last_seen))?;
            size = checked_size_add(size, evidence_wire_size(&row.evidence)?)?;
        }
        Ok(())
    }

    pub fn encode(&self) -> Result<Vec<u8>, AuthorityCodecError> {
        self.validate()?;
        let scope_count = u32::try_from(self.scopes.len())
            .map_err(|_| AuthorityCodecError::Invalid("scope count exceeds index range"))?;
        let mut encoder = Encoder::new(AuthorityWriter(Vec::new()));
        encoder.array(5).map_err(encode_error)?;
        encoder.u8(4).map_err(encode_error)?;
        encoder.u32(self.resource_count).map_err(encode_error)?;
        encode_array(&mut encoder, self.scopes.len())?;
        self.scopes
            .iter()
            .try_for_each(|scope| encode_scope(&mut encoder, scope))?;
        encode_array(&mut encoder, self.parent_links.len())?;
        self.parent_links.iter().try_for_each(|link| {
            let (parent_scope, child_scope) = decision::parent_link_wire(*link, scope_count)
                .ok_or(AuthorityCodecError::Invalid(
                    "parent link scope index out of range",
                ))?;
            encoder.array(2).map_err(encode_error)?;
            encoder.u32(parent_scope).map_err(encode_error)?;
            encoder.u32(child_scope).map_err(encode_error)?;
            Ok::<(), AuthorityCodecError>(())
        })?;
        encode_array(&mut encoder, self.retirement_members.len())?;
        self.retirement_members
            .iter()
            .try_for_each(|row| row.encode(&mut encoder))?;
        Ok(encoder.into_writer().0)
    }

    pub fn decode(bytes: &'a [u8]) -> Result<Self, AuthorityCodecError> {
        if bytes.len() > MAX_AUTHORITY_BYTES {
            return Err(AuthorityCodecError::Invalid("encoded bytes exceed limit"));
        }
        let mut decoder = Decoder::new(bytes);
        read_array(&mut decoder, 5)?;
        if decoder.u8()? != 4 {
            return Err(AuthorityCodecError::Invalid("unsupported version"));
        }
        let resource_count = decoder.u32()?;
        if resource_count > MAX_RESOURCE_COUNT {
            return Err(AuthorityCodecError::Invalid("resource count exceeds limit"));
        }
        let scopes = read_rows(&mut decoder, MAX_SCOPES, 48, decode_scope)?;
        let scope_count = u32::try_from(scopes.len())
            .map_err(|_| AuthorityCodecError::Invalid("scope count exceeds index range"))?;
        let parent_links = read_rows(&mut decoder, MAX_PARENT_LINKS, 3, |input| {
            decode_parent_link(input, scope_count)
        })?;
        let retirement_members = read_rows(
            &mut decoder,
            MAX_RETIREMENT_MEMBERS,
            8,
            ResourceScope::decode,
        )?;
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

fn encode_array(
    encoder: &mut Encoder<AuthorityWriter>,
    count: usize,
) -> Result<(), AuthorityCodecError> {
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
    encoder: &mut Encoder<AuthorityWriter>,
    scope: &AuthorityScope<'_>,
) -> Result<(), AuthorityCodecError> {
    encoder.array(4).map_err(encode_error)?;
    encoder.bytes(scope.key).map_err(encode_error)?;
    encode_array(encoder, scope.sweeps.len())?;
    scope
        .sweeps
        .iter()
        .try_for_each(|sweep| sweep.encode(encoder))?;
    for members in [&scope.members, &scope.retired_members] {
        encode_array(encoder, members.len())?;
        members
            .iter()
            .try_for_each(|member| member.encode(encoder))?;
    }
    Ok(())
}

fn decode_outcome_record(input: &mut Decoder<'_>) -> Result<RecordOutcome, AuthorityCodecError> {
    decode_outcome(input.u8()?)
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

fn cbor_head_size(value: u64) -> usize {
    match value {
        0..=23 => 1,
        24..=0xff => 2,
        0x100..=0xffff => 3,
        0x1_0000..=0xffff_ffff => 5,
        _ => 9,
    }
}

fn cbor_uint_size(value: u64) -> usize {
    cbor_head_size(value)
}

fn cbor_array_size(count: usize) -> Result<usize, AuthorityCodecError> {
    let count = u64::try_from(count)
        .map_err(|_| AuthorityCodecError::Invalid("array count exceeds CBOR limit"))?;
    Ok(cbor_head_size(count))
}

fn cbor_bytes_size(length: usize) -> Result<usize, AuthorityCodecError> {
    let length = u64::try_from(length)
        .map_err(|_| AuthorityCodecError::Invalid("encoded bytes exceed limit"))?;
    let size = usize::try_from(length)
        .map_err(|_| AuthorityCodecError::Invalid("encoded bytes exceed limit"))?;
    cbor_head_size(length)
        .checked_add(size)
        .ok_or(AuthorityCodecError::Invalid("encoded bytes exceed limit"))
}

fn cbor_text_size(length: usize) -> Result<usize, AuthorityCodecError> {
    cbor_bytes_size(length)
}

fn cbor_int_size(value: i64) -> usize {
    cbor_head_size(if value < 0 { !value } else { value }.unsigned_abs())
}

fn checked_size_add(left: usize, right: usize) -> Result<usize, AuthorityCodecError> {
    let size = left
        .checked_add(right)
        .ok_or(AuthorityCodecError::Invalid("encoded bytes exceed limit"))?;
    if size > MAX_AUTHORITY_BYTES {
        return Err(AuthorityCodecError::Invalid("encoded bytes exceed limit"));
    }
    Ok(size)
}

fn evidence_wire_size(evidence: &SweepEvidence<'_>) -> Result<usize, AuthorityCodecError> {
    if evidence.completed_sweeps.len() > 2 {
        return Err(AuthorityCodecError::Invalid("invalid scope evidence"));
    }
    let mut size = cbor_text_size(evidence.observed_sweep.len())?;
    size = checked_size_add(size, cbor_array_size(evidence.completed_sweeps.len())?)?;
    for sweep in &evidence.completed_sweeps {
        size = checked_size_add(size, cbor_text_size(sweep.len())?)?;
    }
    checked_size_add(size, cbor_uint_size(u64::from(evidence.missing_complete)))
}

fn persisted_scope_key_valid(bytes: &[u8]) -> bool {
    let mut cursor = ScopeKeyCursor { bytes, offset: 0 };
    let Some(account) = cursor
        .text()
        .and_then(|value| inventory_core::inventory::AccountId::parse(value).ok())
    else {
        return false;
    };
    let Some(region) = cursor
        .text()
        .and_then(|value| inventory_core::inventory::Region::parse(value).ok())
    else {
        return false;
    };
    let Some(service) = cursor
        .text()
        .and_then(|value| inventory_core::inventory::ServiceId::parse(value).ok())
    else {
        return false;
    };
    let Some(operation) = cursor
        .text()
        .and_then(|value| inventory_core::inventory::OperationId::parse(value).ok())
    else {
        return false;
    };
    let parent = match cursor.byte() {
        Some(0) => None,
        Some(1) => {
            let Some(parent_account) = cursor
                .text()
                .and_then(|value| inventory_core::inventory::AccountId::parse(value).ok())
            else {
                return false;
            };
            let Some(parent_region) = cursor
                .text()
                .and_then(|value| inventory_core::inventory::Region::parse(value).ok())
            else {
                return false;
            };
            let Some(kind) = cursor
                .text()
                .and_then(|value| inventory_core::inventory::Kind::parse(value).ok())
            else {
                return false;
            };
            let Some(id) = cursor
                .text()
                .and_then(|value| inventory_core::inventory::ResourceId::parse(value).ok())
            else {
                return false;
            };
            Some(inventory_core::inventory::ResourceKey {
                account: parent_account,
                region: parent_region,
                kind,
                id,
            })
        }
        _ => return false,
    };
    let Ok(mut scope) =
        inventory_core::inventory::ScopeKey::new(account, region, service, operation, parent)
    else {
        return false;
    };
    if cursor.finished() {
        return true;
    }
    if cursor.byte() != Some(1) {
        return false;
    }
    let Some(branch) = cursor.text() else {
        return false;
    };
    if !branch.is_empty() {
        let Ok(updated) = scope.with_branch(branch.to_owned()) else {
            return false;
        };
        scope = updated;
    }
    match cursor.byte() {
        Some(0) => {}
        Some(1) => {
            let Some(context) = cursor.take(32) else {
                return false;
            };
            let Ok(context) = <[u8; 32]>::try_from(context) else {
                return false;
            };
            scope = scope.with_context(inventory_core::record::ContentHash::from_bytes(context));
        }
        _ => return false,
    }
    if scope.branch().is_none() && scope.context().is_none() {
        return false;
    }
    cursor.finished()
}

struct ScopeKeyCursor<'a> {
    bytes: &'a [u8],
    offset: usize,
}

impl<'a> ScopeKeyCursor<'a> {
    fn byte(&mut self) -> Option<u8> {
        let byte = *self.bytes.get(self.offset)?;
        self.offset = self.offset.checked_add(1)?;
        Some(byte)
    }

    fn take(&mut self, length: usize) -> Option<&'a [u8]> {
        let end = self.offset.checked_add(length)?;
        let bytes = self.bytes.get(self.offset..end)?;
        self.offset = end;
        Some(bytes)
    }

    fn text(&mut self) -> Option<&'a str> {
        let length = u32::from_be_bytes([self.byte()?, self.byte()?, self.byte()?, self.byte()?]);
        let length = usize::try_from(length).ok()?;
        std::str::from_utf8(self.take(length)?).ok()
    }

    fn finished(&self) -> bool {
        self.offset == self.bytes.len()
    }
}

fn decode_parent_link(
    decoder: &mut Decoder<'_>,
    scope_count: u32,
) -> Result<ParentLink, AuthorityCodecError> {
    read_array(decoder, 2)?;
    let parent_scope = decoder.u32()?;
    let child_scope = decoder.u32()?;
    decision::admit_parent_link(parent_scope, child_scope, scope_count).ok_or(
        AuthorityCodecError::Invalid("parent link scope index out of range"),
    )
}

fn decode_scope<'a>(decoder: &mut Decoder<'a>) -> Result<AuthorityScope<'a>, AuthorityCodecError> {
    read_array(decoder, 4)?;
    let key = decoder.bytes()?;
    if key.is_empty() || key.len() > MAX_SCOPE_BYTES {
        return Err(AuthorityCodecError::Invalid("invalid scope evidence"));
    }
    let sweeps = read_rows(decoder, MAX_SCOPE_SWEEPS, 8, SweepOutcome::decode)?;
    let members = read_rows(decoder, MAX_SCOPE_MEMBERS, 8, ScopeMember::decode)?;
    Ok(AuthorityScope {
        key,
        sweeps,
        members,
        retired_members: read_rows(decoder, MAX_SCOPE_MEMBERS, 8, ScopeMember::decode)?,
    })
}

fn read_rows<'a, T>(
    decoder: &mut Decoder<'a>,
    maximum: usize,
    minimum_row_bytes: usize,
    mut decode: impl FnMut(&mut Decoder<'a>) -> Result<T, AuthorityCodecError>,
) -> Result<Vec<T>, AuthorityCodecError> {
    let count = read_count(decoder, maximum)?;
    let remaining = decoder.input().len().saturating_sub(decoder.position());
    if count.saturating_mul(minimum_row_bytes) > remaining {
        return Err(AuthorityCodecError::Cbor);
    }
    let mut rows = Vec::new();
    rows.try_reserve_exact(count)
        .map_err(|_| AuthorityCodecError::Invalid("row allocation failed"))?;
    for _ in 0..count {
        rows.push(decode(decoder)?);
    }
    Ok(rows)
}

fn unique<T: Ord>(
    keys: impl ExactSizeIterator<Item = T> + Clone,
) -> Result<(), AuthorityCodecError> {
    if keys.clone().is_sorted_by(|a, b| a < b) {
        return Ok(());
    }
    let mut sorted = Vec::new();
    sorted
        .try_reserve_exact(keys.len())
        .map_err(|_| AuthorityCodecError::Invalid("index allocation failed"))?;
    sorted.extend(keys);
    sorted.sort_unstable();
    if sorted
        .windows(2)
        .any(|pair| matches!(pair, [a, b] if a == b))
    {
        return Err(AuthorityCodecError::Invalid("duplicate authority key"));
    }
    Ok(())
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

fn encode_error(error: minicbor::encode::Error<AuthorityCodecError>) -> AuthorityCodecError {
    match error.into_write() {
        Some(error) => error,
        None => AuthorityCodecError::Invalid("CBOR encoding failed"),
    }
}

#[cfg(kani)]
mod proofs;
