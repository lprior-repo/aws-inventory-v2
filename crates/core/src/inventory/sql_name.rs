use super::InventoryError;

pub const MAX_SQL_NAME_BYTES: usize = 63;
pub const MAX_DERIVED_SQL_NAME_BYTES: usize = 128;
const PREFIX_BYTES: usize = 54;
const SUFFIX_BYTES: usize = 8;

const _: () = assert!(MAX_SQL_NAME_BYTES == PREFIX_BYTES + 1 + SUFFIX_BYTES);
const _: () = assert!(MAX_SQL_NAME_BYTES < MAX_DERIVED_SQL_NAME_BYTES);

pub fn shorten_sql_name(mut name: String) -> Result<String, InventoryError> {
    if name.len() > MAX_DERIVED_SQL_NAME_BYTES || !name.is_ascii() {
        return Err(InventoryError::SqlName);
    }
    if name.len() > MAX_SQL_NAME_BYTES {
        let hash = blake3::hash(name.as_bytes()).to_hex();
        let suffix = hash.get(..SUFFIX_BYTES).ok_or(InventoryError::SqlName)?;
        name.truncate(PREFIX_BYTES);
        name.push('_');
        name.push_str(suffix);
    }
    Ok(name)
}
