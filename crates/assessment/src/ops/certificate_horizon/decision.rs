use super::CertificateHorizonConclusion;
use crate::ops::certificate_expiry::CertificateExpiryValue;
use inventory_core::inventory::EpochMillis;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(state: int, remaining_millis: int))]
pub(super) enum CertificateHorizonState {
    #[cfg_attr(flux, flux::variant((i64[@remaining]) -> CertificateHorizonState[0, remaining]))]
    Flagged { remaining_millis: i64 },
    #[cfg_attr(flux, flux::variant(CertificateHorizonState[1, 0]))]
    OutsideHorizon,
    #[cfg_attr(flux, flux::variant(CertificateHorizonState[2, 0]))]
    Unknown,
}

#[cfg_attr(flux, flux::sig(fn(
    expiry: CertificateExpiryValue,
    as_of: EpochMillis,
    horizon_millis: i64{v: 0 <= v},
) -> CertificateHorizonState[
    match expiry {
        CertificateExpiryValue::Known(known_expiry) =>
            if 0 <= known_expiry && 0 <= as_of && 0 <= horizon_millis
                && as_of <= known_expiry && known_expiry - as_of <= horizon_millis { 0 } else { 1 },
        CertificateExpiryValue::Unknown => 2,
    },
    match expiry {
        CertificateExpiryValue::Known(known_expiry) =>
            if 0 <= known_expiry && 0 <= as_of && 0 <= horizon_millis
                && as_of <= known_expiry && known_expiry - as_of <= horizon_millis {
                known_expiry - as_of
            } else {
                0
            },
        CertificateExpiryValue::Unknown => 0,
    }
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match (expiry, result) {
        (CertificateExpiryValue::Known(known_expiry), CertificateHorizonState::Flagged { remaining_millis }) =>
            0 <= known_expiry.value() as int
                && 0 <= as_of.value() as int
                && 0 <= horizon_millis as int
                && as_of.value() as int <= known_expiry.value() as int
                && known_expiry.value() as int - as_of.value() as int <= horizon_millis as int
                && remaining_millis as int == known_expiry.value() as int - as_of.value() as int,
        (CertificateExpiryValue::Known(known_expiry), CertificateHorizonState::OutsideHorizon) =>
            !(0 <= known_expiry.value() as int
                && 0 <= as_of.value() as int
                && 0 <= horizon_millis as int
                && as_of.value() as int <= known_expiry.value() as int
                && known_expiry.value() as int - as_of.value() as int <= horizon_millis as int),
        (CertificateExpiryValue::Unknown, CertificateHorizonState::Unknown) => true,
        _ => false,
    },
))]
pub(super) fn classify_expiry(
    expiry: CertificateExpiryValue,
    as_of: EpochMillis,
    horizon_millis: i64,
) -> CertificateHorizonState {
    match expiry {
        CertificateExpiryValue::Known(known_expiry) => {
            classify_known_expiry(known_expiry, as_of, horizon_millis)
        }
        CertificateExpiryValue::Unknown => CertificateHorizonState::Unknown,
    }
}

#[cfg_attr(flux, flux::sig(fn(
    expiry: EpochMillis[@expiry],
    as_of: EpochMillis[@as_of],
    horizon_millis: i64[@horizon],
) -> CertificateHorizonState[
    if 0 <= expiry && 0 <= as_of && 0 <= horizon
        && as_of <= expiry && expiry - as_of <= horizon { 0 } else { 1 },
    if 0 <= expiry && 0 <= as_of && 0 <= horizon
        && as_of <= expiry && expiry - as_of <= horizon { expiry - as_of } else { 0 }
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        CertificateHorizonState::Flagged { remaining_millis } =>
            0 <= expiry.value() as int
                && 0 <= as_of.value() as int
                && 0 <= horizon_millis as int
                && as_of.value() as int <= expiry.value() as int
                && expiry.value() as int - as_of.value() as int <= horizon_millis as int
                && remaining_millis as int == expiry.value() as int - as_of.value() as int,
        CertificateHorizonState::OutsideHorizon =>
            !(0 <= expiry.value() as int
                && 0 <= as_of.value() as int
                && 0 <= horizon_millis as int
                && as_of.value() as int <= expiry.value() as int
                && expiry.value() as int - as_of.value() as int <= horizon_millis as int),
        CertificateHorizonState::Unknown => false,
    },
))]
pub(super) fn classify_known_expiry(
    expiry: EpochMillis,
    as_of: EpochMillis,
    horizon_millis: i64,
) -> CertificateHorizonState {
    classify_epoch_millis(expiry.value(), as_of.value(), horizon_millis)
}

#[cfg_attr(flux, flux::sig(fn(
    expiry_millis: i64[@expiry],
    as_of_millis: i64[@as_of],
    horizon_millis: i64[@horizon],
) -> CertificateHorizonState[
    if 0 <= expiry && 0 <= as_of && 0 <= horizon
        && as_of <= expiry && expiry - as_of <= horizon { 0 } else { 1 },
    if 0 <= expiry && 0 <= as_of && 0 <= horizon
        && as_of <= expiry && expiry - as_of <= horizon { expiry - as_of } else { 0 }
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        CertificateHorizonState::Flagged { remaining_millis } =>
            0 <= expiry_millis as int
                && 0 <= as_of_millis as int
                && 0 <= horizon_millis as int
                && as_of_millis as int <= expiry_millis as int
                && expiry_millis as int - as_of_millis as int <= horizon_millis as int
                && remaining_millis as int == expiry_millis as int - as_of_millis as int,
        CertificateHorizonState::OutsideHorizon =>
            !(0 <= expiry_millis as int
                && 0 <= as_of_millis as int
                && 0 <= horizon_millis as int
                && as_of_millis as int <= expiry_millis as int
                && expiry_millis as int - as_of_millis as int <= horizon_millis as int),
        CertificateHorizonState::Unknown => false,
    },
))]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
fn classify_epoch_millis(
    expiry_millis: i64,
    as_of_millis: i64,
    horizon_millis: i64,
) -> CertificateHorizonState {
    if as_of_millis < 0 || expiry_millis < as_of_millis || horizon_millis < 0 {
        return CertificateHorizonState::OutsideHorizon;
    }

    let Some(remaining_millis) = expiry_millis.checked_sub(as_of_millis) else {
        return CertificateHorizonState::OutsideHorizon;
    };
    if remaining_millis <= horizon_millis {
        CertificateHorizonState::Flagged { remaining_millis }
    } else {
        CertificateHorizonState::OutsideHorizon
    }
}

#[cfg_attr(flux, flux::sig(fn(has_flagged: bool, has_unknown: bool, complete: bool) -> CertificateHorizonConclusion[
    if !complete || has_unknown { 2 } else if has_flagged { 1 } else { 0 }
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if !complete || has_unknown {
        CertificateHorizonConclusion::Unknown
    } else if has_flagged {
        CertificateHorizonConclusion::Findings
    } else {
        CertificateHorizonConclusion::Clear
    },
))]
pub(super) fn conclusion(
    has_flagged: bool,
    has_unknown: bool,
    complete: bool,
) -> CertificateHorizonConclusion {
    if !complete || has_unknown {
        CertificateHorizonConclusion::Unknown
    } else if has_flagged {
        CertificateHorizonConclusion::Findings
    } else {
        CertificateHorizonConclusion::Clear
    }
}
