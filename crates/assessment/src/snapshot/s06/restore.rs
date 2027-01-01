use super::{AuthorityCodecError, AuthoritySnapshot};
use inventory_core::inventory::ResourceKey;

#[derive(Default)]
pub struct AuthoritySlot<'a> {
    verified: Option<AuthoritySnapshot<'a>>,
}

#[derive(Default)]
pub struct NativeAuthoritySlot<'a> {
    verified: Option<AuthoritySnapshot<'a>>,
}

impl<'a> AuthoritySlot<'a> {
    #[must_use]
    pub fn as_ref(&self) -> Option<&AuthoritySnapshot<'a>> {
        self.verified.as_ref()
    }
}

impl<'a> NativeAuthoritySlot<'a> {
    #[must_use]
    pub fn as_ref(&self) -> Option<&AuthoritySnapshot<'a>> {
        self.verified.as_ref()
    }
}

pub fn restore_native_into<'a>(
    bytes: &'a [u8],
    resources: &[ResourceKey],
    sources: &[(u32, &[u8])],
    destination: &mut NativeAuthoritySlot<'a>,
) -> Result<(), AuthorityCodecError> {
    let verified = AuthoritySnapshot::decode_native(bytes, resources, sources)?;
    destination.verified = Some(verified);
    Ok(())
}

pub fn restore_into<'a>(
    bytes: &'a [u8],
    destination: &mut AuthoritySlot<'a>,
) -> Result<(), AuthorityCodecError> {
    let verified = AuthoritySnapshot::decode(bytes)?;
    destination.verified = Some(verified);
    Ok(())
}
