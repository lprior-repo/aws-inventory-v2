#[cfg(inventory_verus)]
use vstd::prelude::*;

pub const BASIS_ABSENT: u8 = 0;
pub const BASIS_KNOWN_ZERO: u8 = 1;
pub const BASIS_GROSS: u8 = 2;
pub const BASIS_INCREMENTAL: u8 = 3;
pub const BASIS_UNCERTAIN: u8 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AmountBasis {
    Absent,
    KnownZero,
    Gross { usd_micros: u64 },
    Incremental { usd_micros: u64 },
    Uncertain { usd_micros: u64 },
}

#[cfg_attr(
    flux,
    flux::sig(fn(digest_a: [u8; 32], period_a: u64, digest_b: [u8; 32], period_b: u64) -> bool[digest_a == digest_b && period_a == period_b])
)]
#[cfg_attr(
    inventory_verus,
    verus_spec(observation_key_eq => ensures
        observation_key_eq <==> (digest_a == digest_b && period_a == period_b),
        observation_key_eq <==> (
            (forall |i: int| #![trigger digest_a[i]] 0 <= i < 32 ==> digest_a[i] == digest_b[i])
            && period_a == period_b
        ),
    )
)]
pub fn observation_key_eq(
    digest_a: [u8; 32],
    period_a: u64,
    digest_b: [u8; 32],
    period_b: u64,
) -> bool {
    digest_a == digest_b && period_a == period_b
}

#[cfg_attr(
    flux,
    flux::sig(fn(code: u8) -> bool[(code == BASIS_ABSENT) != (code == BASIS_KNOWN_ZERO)])
)]
#[cfg_attr(
    inventory_verus,
    verus_spec(absent_never_zero => ensures
        absent_never_zero(code) <==> (code == BASIS_ABSENT \/ code == BASIS_KNOWN_ZERO),
    )
)]
pub fn absent_never_zero(code: u8) -> bool {
    (code == BASIS_ABSENT) != (code == BASIS_KNOWN_ZERO)
}

#[cfg_attr(
    inventory_verus,
    verus_spec(amount_basis_code => ensures
        absent_never_zero(amount_basis_code(AmountBasis::Absent)),
        absent_never_zero(amount_basis_code(AmountBasis::KnownZero)),
        amount_basis_code(AmountBasis::Absent) != amount_basis_code(AmountBasis::KnownZero),
    )
)]
pub fn amount_basis_code(basis: AmountBasis) -> u8 {
    match basis {
        AmountBasis::Absent => BASIS_ABSENT,
        AmountBasis::KnownZero => BASIS_KNOWN_ZERO,
        AmountBasis::Gross { .. } => BASIS_GROSS,
        AmountBasis::Incremental { .. } => BASIS_INCREMENTAL,
        AmountBasis::Uncertain { .. } => BASIS_UNCERTAIN,
    }
}

#[cfg_attr(
    inventory_verus,
    verus_spec(estimate_is_absent => ensures
        estimate_is_absent(basis) ==> amount_basis_code(basis) == BASIS_ABSENT,
        !estimate_is_absent(basis) ==> amount_basis_code(basis) != BASIS_ABSENT,
    )
)]
pub fn estimate_is_absent(basis: AmountBasis) -> bool {
    matches!(basis, AmountBasis::Absent)
}

#[cfg_attr(
    inventory_verus,
    verus_spec(estimate_is_known_zero => ensures
        estimate_is_known_zero(basis) ==> amount_basis_code(basis) == BASIS_KNOWN_ZERO,
        !estimate_is_known_zero(basis) ==> amount_basis_code(basis) != BASIS_KNOWN_ZERO,
    )
)]
pub fn estimate_is_known_zero(basis: AmountBasis) -> bool {
    matches!(basis, AmountBasis::KnownZero)
}