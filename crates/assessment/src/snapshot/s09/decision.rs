#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, PartialEq, Eq)]
pub struct Evidence<K, T> {
    pub key: K,
    pub observation: Option<T>,
}

#[cfg_attr(inventory_verus, verus_spec(row => ensures
    row.key == key, row.observation == observation,
    observation.is_none() ==> row.observation.is_none(),
))]
pub(crate) fn retain<K, T>(key: K, observation: Option<T>) -> Evidence<K, T> {
    Evidence { key, observation }
}

#[cfg_attr(flux, flux::sig(fn(count: usize, id_len: usize) -> bool[0 < count && count <= 4096 && 0 < id_len && id_len <= 128]))]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == (0 < count <= 4096 && 0 < id_len <= 128),
))]
pub(crate) fn request_admitted(count: usize, id_len: usize) -> bool {
    count > 0 && count <= 4096 && id_len > 0 && id_len <= 128
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (pinned@ == current@ && requested == received && 1 <= requested <= 64),
    result.is_some() ==> result.unwrap() == batch,
))]
pub(crate) fn accept_batch<T>(
    pinned: &str,
    current: &str,
    requested: usize,
    received: usize,
    batch: T,
) -> Option<T> {
    if pinned == current && requested == received && requested > 0 && requested <= 64 {
        Some(batch)
    } else {
        None
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Settlement<T, E> {
    Commit(T),
    Rollback(E),
    Cancel,
}

#[cfg_attr(inventory_verus, verus_spec(outcome => ensures
    (outcome is Cancel) == cancelled,
    (outcome is Commit) == (!cancelled && draft.is_ok()),
    match outcome {
        Settlement::Commit(value) => !cancelled && draft == Ok(value),
        Settlement::Rollback(error) => !cancelled && draft == Err(error),
        Settlement::Cancel => cancelled,
    },
))]
pub(crate) fn settle<T, E>(draft: Result<T, E>, cancelled: bool) -> Settlement<T, E> {
    if cancelled {
        return Settlement::Cancel;
    }
    match draft {
        Ok(value) => Settlement::Commit(value),
        Err(error) => Settlement::Rollback(error),
    }
}
