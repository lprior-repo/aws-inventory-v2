use super::super::ProbeError;
use std::{io::Read, path::Path};

const MAX_CATALOG_BYTES: u64 = 67_108_864;
const MAX_CATALOG_READ_BYTES: u64 = 67_108_865;
const MAX_CA_BYTES: u64 = 1_048_576;
const MAX_CA_READ_BYTES: u64 = 1_048_577;

pub(super) fn load(catalog: &Path, ca_bundle: &Path) -> Result<(Vec<u8>, Vec<u8>), ProbeError> {
    Ok((
        read_bounded(catalog, MAX_CATALOG_BYTES, MAX_CATALOG_READ_BYTES)?,
        read_bounded(ca_bundle, MAX_CA_BYTES, MAX_CA_READ_BYTES)?,
    ))
}

fn read_bounded(path: &Path, limit: u64, read_limit: u64) -> Result<Vec<u8>, ProbeError> {
    let file = crate::files::regular_input(path)?;
    let length = file.metadata()?.len();
    if length > limit {
        return Err(ProbeError::Invalid(
            "probe input exceeds its configured size",
        ));
    }
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(
        usize::try_from(length).map_err(|_| ProbeError::Invalid("probe input size is invalid"))?,
    )?;
    file.take(read_limit).read_to_end(&mut bytes)?;
    if u64::try_from(bytes.len()).map_err(|_| ProbeError::Invalid("probe input size is invalid"))?
        > limit
    {
        return Err(ProbeError::Invalid(
            "probe input exceeds its configured size",
        ));
    }
    Ok(bytes)
}
