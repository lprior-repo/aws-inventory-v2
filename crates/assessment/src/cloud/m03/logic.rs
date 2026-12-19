#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::{prelude::*, string::StringSliceAdditionalSpecFns};

#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) const TOKEN_ABSENT: u8 = 0;
#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) const TOKEN_EMPTY: u8 = 1;
#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) const TOKEN_TOO_LONG: u8 = 2;
#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) const TOKEN_REPEATED: u8 = 3;
#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) const TOKEN_VALID: u8 = 4;
#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) const MAX_PAGE_TOKEN_BYTES: usize = 4096;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if !present { TOKEN_ABSENT } else if bytes == 0 { TOKEN_EMPTY } else if bytes > MAX_PAGE_TOKEN_BYTES { TOKEN_TOO_LONG } else if repeated { TOKEN_REPEATED } else { TOKEN_VALID }
))]
#[cfg_attr(flux, flux::sig(fn(present: bool, bytes: usize, repeated: bool) -> u8{v: (!present && v == 0) || (present && bytes == 0 && v == 1) || (present && bytes > 4096 && v == 2) || (present && bytes > 0 && bytes <= 4096 && repeated && v == 3) || (present && bytes > 0 && bytes <= 4096 && !repeated && v == 4)}))]
pub(crate) fn token_class(present: bool, bytes: usize, repeated: bool) -> u8 {
    if !present {
        TOKEN_ABSENT
    } else if bytes == 0 {
        TOKEN_EMPTY
    } else if bytes > MAX_PAGE_TOKEN_BYTES {
        TOKEN_TOO_LONG
    } else if repeated {
        TOKEN_REPEATED
    } else {
        TOKEN_VALID
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) const RESPONSE_FORBIDDEN: u8 = 0;
#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) const RESPONSE_SUCCESS: u8 = 1;
#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) const RESPONSE_FAILURE: u8 = 2;

#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) const PAGE_COMPLETE: u8 = 0;
#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) const PAGE_PARTIAL: u8 = 1;
#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) const PAGE_CONTINUE: u8 = 2;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if final_page { PAGE_COMPLETE } else if accepted_pages >= max_pages { PAGE_PARTIAL } else { PAGE_CONTINUE }
))]
#[cfg_attr(flux, flux::sig(fn(final_page: bool, accepted_pages: usize, max_pages: usize) -> u8{v: (final_page && v == 0) || (!final_page && accepted_pages >= max_pages && v == 1) || (!final_page && accepted_pages < max_pages && v == 2)}))]
pub(crate) fn page_class(final_page: bool, accepted_pages: usize, max_pages: usize) -> u8 {
    if final_page {
        PAGE_COMPLETE
    } else if accepted_pages >= max_pages {
        PAGE_PARTIAL
    } else {
        PAGE_CONTINUE
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) const SCOPE_UNOBSERVED: u8 = 0;
#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) const SCOPE_INACCESSIBLE: u8 = 1;
#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) const SCOPE_FAILED: u8 = 2;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if denied { SCOPE_INACCESSIBLE } else if valid { SCOPE_UNOBSERVED } else { SCOPE_FAILED }
))]
#[cfg_attr(flux, flux::sig(fn(valid: bool, denied: bool) -> u8{v: (denied && v == 1) || (!denied && valid && v == 0) || (!denied && !valid && v == 2)}))]
pub(crate) fn initial_scope_class(valid: bool, denied: bool) -> u8 {
    if denied {
        SCOPE_INACCESSIBLE
    } else if valid {
        SCOPE_UNOBSERVED
    } else {
        SCOPE_FAILED
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (valid && !denied && !stopped)))]
#[cfg_attr(flux, flux::sig(fn(valid: bool, denied: bool, stopped: bool) -> bool[valid && !denied && !stopped]))]
pub(crate) fn admit_page(valid: bool, denied: bool, stopped: bool) -> bool {
    valid && !denied && !stopped
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn project_number_is_valid(project: &str) -> bool {
        let bytes = project.spec_bytes();
        bytes.len() == 12
            && forall|position: int| 0 <= position < bytes.len() ==>
                48 <= #[trigger] bytes[position] <= 57
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == project_number_is_valid(project)))]
pub(crate) fn project_number_valid(project: &str) -> bool {
    if project.len() != 12 {
        return false;
    }
    let bytes = project.as_bytes();
    let mut index = 0_usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= bytes.len(),
            bytes@ == project.spec_bytes(),
            forall|position: int| 0 <= position < index ==>
                48 <= #[trigger] bytes@[position] <= 57,
        decreases bytes.len() - index,
    ))]
    while index < bytes.len() {
        let Some(byte) = bytes.get(index) else {
            return false;
        };
        if *byte < b'0' || *byte > b'9' {
            return false;
        }
        index = index.saturating_add(1);
    }
    true
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == if status == 403 { RESPONSE_FORBIDDEN } else if status >= 200 && status < 300 { RESPONSE_SUCCESS } else { RESPONSE_FAILURE }))]
#[cfg_attr(flux, flux::sig(fn(status: u16) -> u8{v: (status == 403 && v == 0) || (status >= 200 && status < 300 && v == 1) || (status != 403 && (status < 200 || status >= 300) && v == 2)}))]
pub(crate) fn response_class(status: u16) -> u8 {
    match status {
        403 => RESPONSE_FORBIDDEN,
        200..=299 => RESPONSE_SUCCESS,
        _ => RESPONSE_FAILURE,
    }
}
