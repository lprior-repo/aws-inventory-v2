use super::StoreError;
use inventory_core::inventory::{ResourceKey, ScopeKey};

pub(in crate::inventory) fn encode_scope(scope: &ScopeKey) -> Result<Vec<u8>, StoreError> {
    inventory_core::inventory::page_charge::encode_scope_key(scope)
        .map_err(|_| StoreError::Invalid("scope key exceeds bounds"))
}

pub fn ownership_scope_bytes(scope: &ScopeKey, bindings: &[u8]) -> Result<Vec<u8>, StoreError> {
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
) -> Result<Vec<u8>, StoreError> {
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
        return Err(StoreError::Invalid("scope key exceeds bounds"));
    }
    Ok(bytes)
}

pub(in crate::inventory) fn decode_scope(bytes: &[u8]) -> Result<ScopeKey, StoreError> {
    let mut cursor = Cursor::new(bytes);
    let account = inventory_core::inventory::AccountId::parse(cursor.text()?)?;
    let region = inventory_core::inventory::Region::parse(cursor.text()?)?;
    let service = inventory_core::inventory::ServiceId::parse(cursor.text()?)?;
    let operation = inventory_core::inventory::OperationId::parse(cursor.text()?)?;
    let parent = match cursor.byte()? {
        0 => None,
        1 => Some(decode_resource_from(&mut cursor)?),
        2..=u8::MAX => return Err(StoreError::Invalid("scope parent marker")),
    };
    let mut scope = ScopeKey::new(account, region, service, operation, parent)?;
    if !cursor.finished() {
        if cursor.byte()? != 1 {
            return Err(StoreError::Invalid("scope extension version"));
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
                    .ok_or(StoreError::Invalid("scope context offset overflow"))?;
                let digest = cursor
                    .bytes
                    .get(cursor.offset..end)
                    .ok_or(StoreError::Invalid("truncated scope context"))?
                    .try_into()
                    .map_err(|_| StoreError::Invalid("invalid scope context digest"))?;
                cursor.offset = end;
                scope = scope.with_context(inventory_core::record::ContentHash::from_bytes(digest));
            }
            2..=u8::MAX => return Err(StoreError::Invalid("scope context marker")),
        }
        if scope.branch().is_none() && scope.context().is_none() {
            return Err(StoreError::Invalid("empty scope extension"));
        }
    }
    if !cursor.finished() {
        return Err(StoreError::Invalid("trailing scope bytes"));
    }
    Ok(scope)
}

pub(in super::super) fn resource_bytes(key: &ResourceKey) -> Result<Vec<u8>, StoreError> {
    let mut out = Vec::new();
    put_resource(&mut out, key)?;
    Ok(out)
}
fn put_resource(out: &mut Vec<u8>, key: &ResourceKey) -> Result<(), StoreError> {
    put_text(out, key.account.as_str())?;
    put_text(out, key.region.as_str())?;
    put_text(out, key.kind.as_str())?;
    put_text(out, key.id.as_str())?;
    Ok(())
}
pub(in super::super) fn decode_resource(bytes: &[u8]) -> Result<ResourceKey, StoreError> {
    let mut cursor = Cursor::new(bytes);
    let key = decode_resource_from(&mut cursor)?;
    if !cursor.finished() {
        return Err(StoreError::Invalid("trailing resource bytes"));
    }
    Ok(key)
}
fn decode_resource_from(cursor: &mut Cursor<'_>) -> Result<ResourceKey, StoreError> {
    Ok(ResourceKey {
        account: inventory_core::inventory::AccountId::parse(cursor.text()?)?,
        region: inventory_core::inventory::Region::parse(cursor.text()?)?,
        kind: inventory_core::inventory::Kind::parse(cursor.text()?)?,
        id: inventory_core::inventory::ResourceId::parse(cursor.text()?)?,
    })
}
pub(in crate::inventory) fn put_text(out: &mut Vec<u8>, text: &str) -> Result<(), StoreError> {
    let size =
        u32::try_from(text.len()).map_err(|_| StoreError::Invalid("binary key field too large"))?;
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
    pub(in crate::inventory) fn byte(&mut self) -> Result<u8, StoreError> {
        let byte = self
            .bytes
            .get(self.offset)
            .copied()
            .ok_or(StoreError::Invalid("truncated binary key"))?;
        self.offset = self
            .offset
            .checked_add(1)
            .ok_or(StoreError::Invalid("binary offset overflow"))?;
        Ok(byte)
    }
    pub(in crate::inventory) fn text(&mut self) -> Result<&'a str, StoreError> {
        let length = u32::from_be_bytes([self.byte()?, self.byte()?, self.byte()?, self.byte()?]);
        let size =
            usize::try_from(length).map_err(|_| StoreError::Invalid("binary length overflow"))?;
        let end = self
            .offset
            .checked_add(size)
            .ok_or(StoreError::Invalid("binary offset overflow"))?;
        let value = std::str::from_utf8(
            self.bytes
                .get(self.offset..end)
                .ok_or(StoreError::Invalid("truncated binary key"))?,
        )
        .map_err(|_| StoreError::Invalid("invalid UTF-8 in binary key"))?;
        self.offset = end;
        Ok(value)
    }
    pub(in crate::inventory) fn finished(&self) -> bool {
        self.offset == self.bytes.len()
    }
}
