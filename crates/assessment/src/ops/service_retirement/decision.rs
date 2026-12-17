#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verifier::verify)]
pub(crate) enum NoticeAdmission<T, E> {
    Incomplete,
    Undated,
    Malformed(E),
    Dated(T),
}

#[cfg_attr(
    inventory_verus,
    verus_spec(admitted => ensures
        admitted == (if !identity_ok || !scope_ok {
            NoticeAdmission::Incomplete
        } else {
            match effective {
                None => NoticeAdmission::Undated,
                Some(Err(error)) => NoticeAdmission::Malformed(error),
                Some(Ok(date)) => NoticeAdmission::Dated(date),
            }
        }),
    )
)]
pub(crate) fn admit_notice<T, E>(
    identity_ok: bool,
    scope_ok: bool,
    effective: Option<Result<T, E>>,
) -> NoticeAdmission<T, E> {
    if !identity_ok || !scope_ok {
        return NoticeAdmission::Incomplete;
    }
    match effective {
        None => NoticeAdmission::Undated,
        Some(Err(error)) => NoticeAdmission::Malformed(error),
        Some(Ok(date)) => NoticeAdmission::Dated(date),
    }
}

#[cfg_attr(flux, flux::sig(fn(content_chars: usize) -> bool[content_chars > 0]))]
#[cfg_attr(
    inventory_verus,
    verus_spec(admitted => ensures admitted == (content_chars > 0),)
)]
pub(crate) fn admits_text(content_chars: usize) -> bool {
    content_chars > 0
}

#[cfg_attr(
    flux,
    flux::sig(fn(resource_present: bool, resource_chars: usize) -> bool[!resource_present || resource_chars > 0])
)]
#[cfg_attr(
    inventory_verus,
    verus_spec(admitted => ensures admitted == (!resource_present || resource_chars > 0),)
)]
pub(crate) fn admits_scope(resource_present: bool, resource_chars: usize) -> bool {
    !resource_present || resource_chars > 0
}
