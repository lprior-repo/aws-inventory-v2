use super::{AuthorityCodecError, AuthoritySnapshot};

pub fn restore_into<'a>(
    bytes: &'a [u8],
    destination: &mut Option<AuthoritySnapshot<'a>>,
) -> Result<(), AuthorityCodecError> {
    let verified = AuthoritySnapshot::decode(bytes)?;
    *destination = Some(verified);
    Ok(())
}
