use super::StoreError;

#[derive(Debug, thiserror::Error)]
pub enum ScopeKeyError {
    #[error("schema or stored data is invalid: scope key exceeds bounds")]
    ExceedsBounds,
    #[error("schema or stored data is invalid: scope parent marker")]
    ParentMarker,
    #[error("schema or stored data is invalid: scope extension version")]
    ExtensionVersion,
    #[error("schema or stored data is invalid: scope context offset overflow")]
    ContextOffsetOverflow,
    #[error("schema or stored data is invalid: truncated scope context")]
    TruncatedScopeContext,
    #[error("schema or stored data is invalid: invalid scope context digest")]
    InvalidScopeContextDigest,
    #[error("schema or stored data is invalid: scope context marker")]
    ContextMarker,
    #[error("schema or stored data is invalid: empty scope extension")]
    EmptyScopeExtension,
    #[error("schema or stored data is invalid: trailing scope bytes")]
    TrailingScopeBytes,
    #[error("schema or stored data is invalid: trailing resource bytes")]
    TrailingResourceBytes,
    #[error("schema or stored data is invalid: binary key field too large")]
    BinaryKeyFieldTooLarge,
    #[error("schema or stored data is invalid: truncated binary key")]
    TruncatedBinaryKey,
    #[error("schema or stored data is invalid: binary offset overflow")]
    BinaryOffsetOverflow,
    #[error("schema or stored data is invalid: binary length overflow")]
    BinaryLengthOverflow,
    #[error("schema or stored data is invalid: invalid UTF-8 in binary key")]
    InvalidUtf8BinaryKey,
    #[error(transparent)]
    Domain(#[from] inventory_core::inventory::InventoryError),
}
use inventory_core::inventory::{ResourceKey, ScopeKey};

pub(in crate::inventory) fn encode_scope(scope: &ScopeKey) -> Result<Vec<u8>, ScopeKeyError> {
    inventory_core::inventory::page_charge::encode_scope_key(scope)
        .map_err(|_| ScopeKeyError::ExceedsBounds)
}

pub fn ownership_scope_bytes(scope: &ScopeKey, bindings: &[u8]) -> Result<Vec<u8>, ScopeKeyError> {
    use sha2::Digest;
    let context = if scope.context().is_some() || scope.parent().is_some() {
        let mut hash = sha2::Sha256::new();
        hash.update(b"aws-inventory/semantic-authority/v1\0");
        hash.update(bindings);
        Some(inventory_core::record::ContentHash::from_bytes(
            hash.finalize().into(),
        ))
    } else {
        None
    };
    encode_scope_context_legacy(scope, &context)
}

fn encode_scope_context_legacy(
    scope: &ScopeKey,
    context: &Option<inventory_core::record::ContentHash>,
) -> Result<Vec<u8>, ScopeKeyError> {
    let mut bytes = Vec::new();
    put_text(&mut bytes, scope.account().as_str())?;
    put_text(&mut bytes, scope.region().as_str())?;
    put_text(&mut bytes, scope.service().as_str())?;
    put_text(&mut bytes, scope.operation().as_str())?;
    match scope.parent() {
        Some(parent) => {
            bytes.push(1);
            put_resource(&mut bytes, parent)?;
        }
        None => bytes.push(0),
    }
    if scope.branch().is_some() || context.is_some() {
        bytes.push(1);
        put_text(&mut bytes, scope.branch().map_or("", |branch| branch))?;
        match *context {
            Some(present_context) => {
                bytes.push(1);
                bytes.extend_from_slice(present_context.as_bytes());
            }
            None => bytes.push(0),
        }
    }
    if bytes.len() > 16_384 {
        return Err(ScopeKeyError::ExceedsBounds);
    }
    Ok(bytes)
}

pub fn decode_scope(bytes: &[u8]) -> Result<ScopeKey, ScopeKeyError> {
    let mut cursor = Cursor::new(bytes);
    let account = inventory_core::inventory::AccountId::parse(cursor.text()?)?;
    let region = inventory_core::inventory::Region::parse(cursor.text()?)?;
    let service = inventory_core::inventory::ServiceId::parse(cursor.text()?)?;
    let operation = inventory_core::inventory::OperationId::parse(cursor.text()?)?;
    let parent = match cursor.byte()? {
        0 => None,
        1 => Some(decode_resource_from(&mut cursor)?),
        2..=u8::MAX => return Err(ScopeKeyError::ParentMarker),
    };
    let mut scope = ScopeKey::new(account, region, service, operation, parent)?;
    if !cursor.finished() {
        if cursor.byte()? != 1 {
            return Err(ScopeKeyError::ExtensionVersion);
        }
        let branch = cursor.text()?;
        if !branch.is_empty() {
            scope = scope.with_branch(branch.to_owned())?;
        }
        match cursor.byte()? {
            0 => {}
            1 => {
                let end = cursor
                    .offset
                    .checked_add(32)
                    .ok_or(ScopeKeyError::ContextOffsetOverflow)?;
                let digest = cursor
                    .bytes
                    .get(cursor.offset..end)
                    .ok_or(ScopeKeyError::TruncatedScopeContext)?
                    .try_into()
                    .map_err(|_| ScopeKeyError::InvalidScopeContextDigest)?;
                cursor.offset = end;
                scope = scope.with_context(inventory_core::record::ContentHash::from_bytes(digest));
            }
            2..=u8::MAX => return Err(ScopeKeyError::ContextMarker),
        }
        if scope.branch().is_none() && scope.context().is_none() {
            return Err(ScopeKeyError::EmptyScopeExtension);
        }
    }
    if !cursor.finished() {
        return Err(ScopeKeyError::TrailingScopeBytes);
    }
    Ok(scope)
}

pub(in super::super) fn resource_bytes(key: &ResourceKey) -> Result<Vec<u8>, ScopeKeyError> {
    let mut out = Vec::new();
    put_resource(&mut out, key)?;
    Ok(out)
}
fn put_resource(out: &mut Vec<u8>, key: &ResourceKey) -> Result<(), ScopeKeyError> {
    put_text(out, key.account.as_str())?;
    put_text(out, key.region.as_str())?;
    put_text(out, key.kind.as_str())?;
    put_text(out, key.id.as_str())?;
    Ok(())
}
pub(in super::super) fn decode_resource(bytes: &[u8]) -> Result<ResourceKey, ScopeKeyError> {
    let mut cursor = Cursor::new(bytes);
    let key = decode_resource_from(&mut cursor)?;
    if !cursor.finished() {
        return Err(ScopeKeyError::TrailingResourceBytes);
    }
    Ok(key)
}
fn decode_resource_from(cursor: &mut Cursor<'_>) -> Result<ResourceKey, ScopeKeyError> {
    Ok(ResourceKey {
        account: inventory_core::inventory::AccountId::parse(cursor.text()?)?,
        region: inventory_core::inventory::Region::parse(cursor.text()?)?,
        kind: inventory_core::inventory::Kind::parse(cursor.text()?)?,
        id: inventory_core::inventory::ResourceId::parse(cursor.text()?)?,
    })
}
pub(in crate::inventory) fn put_text(out: &mut Vec<u8>, text: &str) -> Result<(), ScopeKeyError> {
    let size =
        u32::try_from(text.len()).map_err(|_| ScopeKeyError::BinaryKeyFieldTooLarge)?;
    out.extend_from_slice(&size.to_be_bytes());
    out.extend_from_slice(text.as_bytes());
    Ok(())
}

pub(in crate::inventory) struct Cursor<'a> {
    pub(in crate::inventory) bytes: &'a [u8],
    pub(in crate::inventory) offset: usize,
}
impl<'a> Cursor<'a> {
    pub(in crate::inventory) fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, offset: 0 }
    }
    pub(in crate::inventory) fn byte(&mut self) -> Result<u8, ScopeKeyError> {
        let byte = self
            .bytes
            .get(self.offset)
            .copied()
            .ok_or(ScopeKeyError::TruncatedBinaryKey)?;
        self.offset = self
            .offset
            .checked_add(1)
            .ok_or(ScopeKeyError::BinaryOffsetOverflow)?;
        Ok(byte)
    }
    pub(in crate::inventory) fn text(&mut self) -> Result<&'a str, ScopeKeyError> {
        let length = u32::from_be_bytes([self.byte()?, self.byte()?, self.byte()?, self.byte()?]);
        let size =
            usize::try_from(length).map_err(|_| ScopeKeyError::BinaryLengthOverflow)?;
        let end = self
            .offset
            .checked_add(size)
            .ok_or(ScopeKeyError::BinaryOffsetOverflow)?;
        let value = std::str::from_utf8(
            self.bytes
                .get(self.offset..end)
                .ok_or(ScopeKeyError::TruncatedBinaryKey)?,
        )
        .map_err(|_| ScopeKeyError::InvalidUtf8BinaryKey)?;
        self.offset = end;
        Ok(value)
    }
    pub(in crate::inventory) fn finished(&self) -> bool {
        self.offset == self.bytes.len()
    }
}
#[cfg(test)]
mod scope_key_error_tests {
    use super::ScopeKeyError;

    #[test]
    fn exceeds_bounds_and_trailing_scope_bytes_are_distinct() {
        assert!(matches!(ScopeKeyError::ExceedsBounds, ScopeKeyError::ExceedsBounds));
        assert!(matches!(ScopeKeyError::TrailingScopeBytes, ScopeKeyError::TrailingScopeBytes));
        assert!(!matches!(ScopeKeyError::ExceedsBounds, ScopeKeyError::TrailingScopeBytes));
        assert_eq!(
            ScopeKeyError::ExceedsBounds.to_string(),
            "schema or stored data is invalid: scope key exceeds bounds"
        );
        assert_eq!(
            ScopeKeyError::TrailingScopeBytes.to_string(),
            "schema or stored data is invalid: trailing scope bytes"
        );
        assert_eq!(
            ScopeKeyError::ParentMarker.to_string(),
            "schema or stored data is invalid: scope parent marker"
        );
        assert_eq!(
            ScopeKeyError::ExtensionVersion.to_string(),
            "schema or stored data is invalid: scope extension version"
        );
        assert_eq!(
            ScopeKeyError::ContextOffsetOverflow.to_string(),
            "schema or stored data is invalid: scope context offset overflow"
        );
        assert_eq!(
            ScopeKeyError::TruncatedScopeContext.to_string(),
            "schema or stored data is invalid: truncated scope context"
        );
        assert_eq!(
            ScopeKeyError::InvalidScopeContextDigest.to_string(),
            "schema or stored data is invalid: invalid scope context digest"
        );
        assert_eq!(
            ScopeKeyError::ContextMarker.to_string(),
            "schema or stored data is invalid: scope context marker"
        );
        assert_eq!(
            ScopeKeyError::EmptyScopeExtension.to_string(),
            "schema or stored data is invalid: empty scope extension"
        );
        assert_eq!(
            ScopeKeyError::TrailingResourceBytes.to_string(),
            "schema or stored data is invalid: trailing resource bytes"
        );
        assert_eq!(
            ScopeKeyError::BinaryKeyFieldTooLarge.to_string(),
            "schema or stored data is invalid: binary key field too large"
        );
        assert_eq!(
            ScopeKeyError::TruncatedBinaryKey.to_string(),
            "schema or stored data is invalid: truncated binary key"
        );
        assert_eq!(
            ScopeKeyError::BinaryOffsetOverflow.to_string(),
            "schema or stored data is invalid: binary offset overflow"
        );
        assert_eq!(
            ScopeKeyError::BinaryLengthOverflow.to_string(),
            "schema or stored data is invalid: binary length overflow"
        );
        assert_eq!(
            ScopeKeyError::InvalidUtf8BinaryKey.to_string(),
            "schema or stored data is invalid: invalid UTF-8 in binary key"
        );
    }
}
