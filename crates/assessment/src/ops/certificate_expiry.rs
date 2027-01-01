use inventory_core::inventory::EpochMillis;
use thiserror::Error;

#[cfg(flux)]
extern crate flux_core;

#[cfg(inventory_verus)]
use vstd::{prelude::*, utf8::encode_utf8};

use self::decision::{Expiry, ParsedExpiry};
use self::identity_storage::{IdentityReservation, compact_identity, reserve_identity_storage};
use super::{
    calendar::MAX_SOURCE_ID_BYTES,
    instant::{InstantError, observe_rfc3339_utc_nanos},
};

#[cfg(test)]
mod capacity_tests;
mod decision;

const MAX_CERTIFICATE_BATCH_RECORDS: usize = 4096;

#[derive(Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct CertificateEvidence {
    pub certificate_id: String,
    pub not_after: Option<String>,
    pub source: CertificateExpirySource,
}

pub type CertificateExpiryValue = Expiry<EpochMillis>;

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(known: bool))]
pub struct CertificateExpiry<T = EpochMillis> {
    certificate_id: String,
    #[cfg_attr(flux, flux::field(Expiry<T>[known]))]
    expiry: Expiry<T>,
    source: CertificateExpirySource,
}

impl CertificateExpiry {
    #[must_use]
    pub fn certificate_id(&self) -> &str {
        &self.certificate_id
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(value => ensures value == self.expiry,))]
    #[must_use]
    pub fn expiry(&self) -> CertificateExpiryValue {
        self.expiry
    }

    #[must_use]
    pub fn source(&self) -> &CertificateExpirySource {
        &self.source
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct CertificateExpirySource {
    source_id: String,
}

#[cfg(inventory_verus)]
verus! {
    impl CertificateExpirySource {
        pub closed spec fn identity(&self) -> Seq<char> { self.source_id@ }

        #[verifier::type_invariant]
        spec fn bounded_identity(self) -> bool {
            0 < encode_utf8(self.source_id@).len() <= MAX_SOURCE_ID_BYTES
        }
    }
}

impl CertificateExpirySource {
    #[cfg_attr(flux, flux::sig(
        fn(String) -> Result<CertificateExpirySource, CertificateEvidenceError{kind:
            kind == 2 || kind == 3 || kind == 5
        }>
    ))]
    pub fn new(source_id: String) -> Result<Self, CertificateEvidenceError> {
        let capacity = source_id.capacity();
        Self::new_with_capacity(source_id, capacity, reserve_identity_storage)
    }

    #[cfg_attr(flux, flux::sig(
        fn<F>(String, usize, F) -> Result<CertificateExpirySource, CertificateEvidenceError{kind:
            kind == 2 || kind == 3 || kind == 5
        }>
    ))]
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result =>
        requires
            {
                let bytes = encode_utf8(source_id@).len();
                capacity > MAX_SOURCE_ID_BYTES && 0 < bytes <= MAX_SOURCE_ID_BYTES ==>
                    reserve.requires((bytes as usize,))
            },
        ensures
            {
                let bytes = encode_utf8(source_id@).len();
                if bytes == 0 {
                    result == Err(CertificateEvidenceError::EmptySource)
                } else if bytes > MAX_SOURCE_ID_BYTES {
                    result == Err(CertificateEvidenceError::SourceTooLong)
                } else {
                    identity_storage::retention_outcome(reserve, capacity, bytes, result is Ok)
                        && match result {
                            Ok(source) => source.identity() == source_id@,
                            Err(error) => error == CertificateEvidenceError::Allocation,
                        }
                }
            },
    ))]
    fn new_with_capacity<F: FnOnce(usize) -> Option<IdentityReservation>>(
        source_id: String,
        capacity: usize,
        reserve: F,
    ) -> Result<Self, CertificateEvidenceError> {
        let source = Self::validate(source_id)?;
        #[cfg(inventory_verus)]
        proof! { use_type_invariant(&source); }
        let resolved_source_id = compact_identity(source.source_id, capacity, reserve)?;
        Ok(Self {
            source_id: resolved_source_id,
        })
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(flux, flux::sig(
        fn(String) -> Result<CertificateExpirySource, CertificateEvidenceError{kind:
            kind == 2 || kind == 3
        }>
    ))]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        {
            let bytes = encode_utf8(source_id@).len();
            if bytes == 0 {
                result == Err(CertificateEvidenceError::EmptySource)
            } else if bytes > MAX_SOURCE_ID_BYTES {
                result == Err(CertificateEvidenceError::SourceTooLong)
            } else {
                match result {
                    Ok(source) => source.identity() == source_id@,
                    Err(_) => false,
                }
            }
        },
    ))]
    fn validate(source_id: String) -> Result<Self, CertificateEvidenceError> {
        match decision::validate_identifier(
            source_id,
            MAX_SOURCE_ID_BYTES,
            CertificateEvidenceError::EmptySource,
            CertificateEvidenceError::SourceTooLong,
        ) {
            Ok(resolved_source_id) => Ok(Self {
                source_id: resolved_source_id,
            }),
            Err(error) => Err(error),
        }
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(value => ensures
        value@ == self.identity(),
        0 < encode_utf8(value@).len() <= MAX_SOURCE_ID_BYTES,
    ))]
    #[must_use]
    pub fn as_str(&self) -> &str {
        #[cfg(inventory_verus)]
        proof! { use_type_invariant(self); }
        self.source_id.as_str()
    }
}

#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(kind: int))]
pub enum CertificateEvidenceError {
    #[error("certificate identity cannot be empty")]
    #[cfg_attr(flux, flux::variant(CertificateEvidenceError[0]))]
    EmptyIdentity,
    #[error("certificate identity exceeds the supported byte limit")]
    #[cfg_attr(flux, flux::variant(CertificateEvidenceError[1]))]
    IdentityTooLong,
    #[error("certificate evidence source cannot be empty")]
    #[cfg_attr(flux, flux::variant(CertificateEvidenceError[2]))]
    EmptySource,
    #[error("certificate evidence source exceeds the supported byte limit")]
    #[cfg_attr(flux, flux::variant(CertificateEvidenceError[3]))]
    SourceTooLong,
    #[error("invalid certificate not-after timestamp")]
    #[cfg_attr(flux, flux::variant(CertificateEvidenceError[4]))]
    InvalidTimestamp,
    #[error("could not retain certificate evidence identity within the capacity limit")]
    #[cfg_attr(flux, flux::variant(CertificateEvidenceError[5]))]
    Allocation,
}

#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum CertificateBatchError {
    #[error("invalid certificate evidence at index {index}: {source}")]
    Invalid {
        index: usize,
        source: CertificateEvidenceError,
    },
    #[error("certificate batch exceeds the {MAX_CERTIFICATE_BATCH_RECORDS}-record limit")]
    TooMany,
    #[error("certificate batch allocation failed")]
    Allocation,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    flux,
    flux::sig(
        fn<T, E>(ParsedExpiry<T, E>[@state])
            -> Result<Expiry<T>[state == 1], CertificateEvidenceError[4]>[state != 2]
    )
)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == match parsed {
        ParsedExpiry::Missing => Ok(Expiry::Unknown),
        ParsedExpiry::Valid(instant) => Ok(Expiry::Known(instant)),
        ParsedExpiry::Invalid(_) => Err(CertificateEvidenceError::InvalidTimestamp),
    },
))]
fn resolve_parsed_expiry<T, E>(
    parsed: ParsedExpiry<T, E>,
) -> Result<Expiry<T>, CertificateEvidenceError> {
    match decision::resolve(parsed) {
        Ok(expiry) => Ok(expiry),
        Err(_) => Err(CertificateEvidenceError::InvalidTimestamp),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(
    fn(&[u8][@bytes], maximum: usize)
        -> Result<(), CertificateEvidenceError[if bytes == 0 { 0 } else { 1 }]>[
            0 < bytes && bytes <= maximum
        ]
))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if identity@.len() == 0 {
        Err(CertificateEvidenceError::EmptyIdentity)
    } else if identity@.len() > maximum {
        Err(CertificateEvidenceError::IdentityTooLong)
    } else {
        Ok(())
    },
))]
fn check_certificate_identity(
    identity: &[u8],
    maximum: usize,
) -> Result<(), CertificateEvidenceError> {
    let bytes = identity.len();
    if bytes == 0 {
        Err(CertificateEvidenceError::EmptyIdentity)
    } else if bytes > maximum {
        Err(CertificateEvidenceError::IdentityTooLong)
    } else {
        Ok(())
    }
}

#[cfg(inventory_verus)]
verus! {
    spec fn expiry_record_result<T>(
        certificate_id: String,
        source: CertificateExpirySource,
        expiry: Result<Expiry<T>, CertificateEvidenceError>,
        maximum: usize,
    ) -> Result<CertificateExpiry<T>, CertificateEvidenceError> {
        let bytes = encode_utf8(certificate_id@).len();
        match expiry {
            Err(error) => Err(error),
            Ok(_) if bytes == 0 => Err(CertificateEvidenceError::EmptyIdentity),
            Ok(_) if bytes > maximum => Err(CertificateEvidenceError::IdentityTooLong),
            Ok(expiry) => Ok(CertificateExpiry { certificate_id, expiry, source }),
        }
    }

    spec fn observed_expiry<T, E>(
        observed: Option<Result<T, E>>,
    ) -> Result<Expiry<T>, CertificateEvidenceError> {
        match observed {
            None => Ok(Expiry::Unknown),
            Some(Ok(instant)) => Ok(Expiry::Known(instant)),
            Some(Err(_)) => Err(CertificateEvidenceError::InvalidTimestamp),
        }
    }

    spec fn observed_epoch_millis(
        observed: Option<Result<i128, InstantError>>,
    ) -> Option<Result<i64, CertificateEvidenceError>> {
        match observed {
            None => None,
            Some(Err(_)) => Some(Err(CertificateEvidenceError::InvalidTimestamp)),
            Some(Ok(nanos)) => Some(match decision::exact_epoch_millis_result(nanos) {
                Some(millis) => Ok(millis),
                None => Err(CertificateEvidenceError::InvalidTimestamp),
            }),
        }
    }

    spec fn retained_expiry_result<F: FnOnce(usize) -> Option<IdentityReservation>>(
        certificate_id: String,
        source: CertificateExpirySource,
        observed: Option<Result<i128, InstantError>>,
        capacity: usize,
        reserve: F,
        result: Result<CertificateExpiry, CertificateEvidenceError>,
    ) -> bool {
        let expiry = observed_expiry(observed_epoch_millis(observed));
        match expiry_record_result(certificate_id, source, expiry, MAX_SOURCE_ID_BYTES) {
            Err(error) => result == Err(error),
            Ok(expected) => identity_storage::retention_outcome(
                reserve, capacity, encode_utf8(expected.certificate_id@).len(), result is Ok,
            ) && match result {
                Err(error) => error == CertificateEvidenceError::Allocation,
                Ok(retained) => retained.certificate_id@ == expected.certificate_id@
                    && (capacity <= MAX_SOURCE_ID_BYTES ==> retained.certificate_id == expected.certificate_id)
                    && retained.source == expected.source
                    && match (expected.expiry, retained.expiry) {
                        (Expiry::Unknown, Expiry::Unknown) => true,
                        (Expiry::Known(millis), Expiry::Known(instant)) => instant@ == millis,
                        _ => false,
                    },
            },
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(
    fn<T, E>(String, CertificateExpirySource, ParsedExpiry<T, E>[@state], usize)
        -> Result<CertificateExpiry<T>[state == 1], CertificateEvidenceError{kind:
            if state == 2 { kind == 4 } else { kind == 0 || kind == 1 }
        }>{ok: ok => state != 2}
))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == expiry_record_result(certificate_id, source, match parsed {
        ParsedExpiry::Missing => Ok(Expiry::Unknown),
        ParsedExpiry::Valid(instant) => Ok(Expiry::Known(instant)),
        ParsedExpiry::Invalid(_) => Err(CertificateEvidenceError::InvalidTimestamp),
    }, maximum),
))]
fn prepare_parsed_expiry<T, E>(
    certificate_id: String,
    source: CertificateExpirySource,
    parsed: ParsedExpiry<T, E>,
    maximum: usize,
) -> Result<CertificateExpiry<T>, CertificateEvidenceError> {
    let expiry = resolve_parsed_expiry(parsed)?;
    let id = certificate_id.as_str();
    match check_certificate_identity(id.as_bytes(), maximum) {
        Ok(()) => Ok(CertificateExpiry {
            certificate_id,
            expiry,
            source,
        }),
        Err(error) => Err(error),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(
    fn<T, E>(String, CertificateExpirySource, Result<T, E>[@valid], usize)
        -> Result<CertificateExpiry<T>[true], CertificateEvidenceError{kind:
            if valid { kind == 0 || kind == 1 } else { kind == 4 }
        }>{ok: ok => valid}
))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == expiry_record_result(certificate_id, source, observed_expiry(Some(parsed)), maximum),
))]
fn expiry_from_parser_result<T, E>(
    certificate_id: String,
    source: CertificateExpirySource,
    parsed: Result<T, E>,
    maximum: usize,
) -> Result<CertificateExpiry<T>, CertificateEvidenceError> {
    prepare_parsed_expiry(
        certificate_id,
        source,
        decision::classify_present(parsed),
        maximum,
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(
    fn<T, E>(String, CertificateExpirySource, Option<Result<T, E>[@valid]>[@present], usize)
        -> Result<CertificateExpiry<T>[present], CertificateEvidenceError{kind:
            if present && !valid { kind == 4 } else { kind == 0 || kind == 1 }
        }>{ok: ok => (!present || valid)}
))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == expiry_record_result(certificate_id, source, observed_expiry(observed), maximum),
    match result {
        Ok(record) => 0 < encode_utf8(record.certificate_id@).len() <= maximum
            && 0 < encode_utf8(record.source.identity()).len() <= MAX_SOURCE_ID_BYTES,
        Err(_) => true,
    },
))]
fn expiry_from_observation<T, E>(
    certificate_id: String,
    source: CertificateExpirySource,
    observed: Option<Result<T, E>>,
    maximum: usize,
) -> Result<CertificateExpiry<T>, CertificateEvidenceError> {
    #[cfg(inventory_verus)]
    proof! { use_type_invariant(&source); }
    match observed {
        Some(parsed) => expiry_from_parser_result(certificate_id, source, parsed, maximum),
        None => prepare_parsed_expiry(
            certificate_id,
            source,
            ParsedExpiry::<T, E>::Missing,
            maximum,
        ),
    }
}

mod identity_storage {
    use super::{CertificateEvidenceError, MAX_SOURCE_ID_BYTES};
    #[cfg(inventory_verus)]
    use vstd::{prelude::*, utf8::encode_utf8};

    #[cfg_attr(inventory_verus, verus_verify)]
    pub(super) struct IdentityReservation {
        storage: String,
        observed_capacity: usize,
    }

    #[cfg(inventory_verus)]
    verus! {
        impl IdentityReservation {
            pub(super) closed spec fn observed_capacity_at_reservation(&self) -> usize {
                self.observed_capacity
            }
        }

        pub(super) open spec fn retention_outcome<F: FnOnce(usize) -> Option<IdentityReservation>>(
            reserve: F, capacity: usize, bytes: nat, retained: bool,
        ) -> bool {
            if capacity <= MAX_SOURCE_ID_BYTES { retained } else {
                exists|reservation: Option<IdentityReservation>|
                    #[trigger] reserve.ensures((bytes as usize,), reservation)
                    && (retained == match reservation {
                        Some(reserved) => bytes <= reserved.observed_capacity_at_reservation()
                            <= MAX_SOURCE_ID_BYTES,
                        None => false,
                    })
            }
        }
    }

    pub(super) fn reserve_identity_storage(bytes: usize) -> Option<IdentityReservation> {
        let mut storage = String::new();
        storage.try_reserve_exact(bytes).ok()?;
        let observed_capacity = storage.capacity();
        Some(IdentityReservation {
            storage,
            observed_capacity,
        })
    }

    #[cfg_attr(flux, flux::sig(fn<F>(String, usize, F) -> Result<String, CertificateEvidenceError[5]>))]
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result =>
        requires
            encode_utf8(identity@).len() <= MAX_SOURCE_ID_BYTES,
            capacity > MAX_SOURCE_ID_BYTES ==>
                reserve.requires((encode_utf8(identity@).len() as usize,)),
        ensures
            capacity <= MAX_SOURCE_ID_BYTES ==> result == Ok(identity),
            retention_outcome(reserve, capacity, encode_utf8(identity@).len(), result is Ok),
            match result {
                Ok(compact) => compact@ == identity@,
                Err(error) => error == CertificateEvidenceError::Allocation,
            },
    ))]
    pub(super) fn compact_identity<F: FnOnce(usize) -> Option<IdentityReservation>>(
        identity: String,
        capacity: usize,
        reserve: F,
    ) -> Result<String, CertificateEvidenceError> {
        if capacity <= MAX_SOURCE_ID_BYTES {
            return Ok(identity);
        }
        let text = identity.as_str();
        let bytes = text.len();
        let Some(IdentityReservation {
            mut storage,
            observed_capacity: reserved,
        }) = reserve(bytes)
        else {
            return Err(CertificateEvidenceError::Allocation);
        };
        let actual_capacity = storage.capacity();
        if reserved != actual_capacity
            || actual_capacity < bytes
            || actual_capacity > MAX_SOURCE_ID_BYTES
        {
            return Err(CertificateEvidenceError::Allocation);
        }
        storage.clear();
        storage.push_str(text);
        if storage.capacity() != actual_capacity {
            return Err(CertificateEvidenceError::Allocation);
        }
        Ok(storage)
    }
}

#[cfg_attr(flux, flux::sig(
    fn(expected: i64) -> Result<EpochMillis[expected], CertificateEvidenceError[4]>[0 <= expected]
))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        Ok(instant) => 0 <= expected && instant@ == expected,
        Err(error) => expected < 0 && error == CertificateEvidenceError::InvalidTimestamp,
    },
))]
fn construct_epoch_millis(expected: i64) -> Result<EpochMillis, CertificateEvidenceError> {
    let Ok(instant) = EpochMillis::new(expected) else {
        return Err(CertificateEvidenceError::InvalidTimestamp);
    };
    if instant.value() != expected {
        return Err(CertificateEvidenceError::InvalidTimestamp);
    }
    Ok(instant)
}

pub fn parse_certificate_expiry(
    evidence: CertificateEvidence,
) -> Result<CertificateExpiry, CertificateEvidenceError> {
    parse_certificate_expiry_with_reservation(evidence, reserve_identity_storage)
}

#[inline]
fn parse_certificate_expiry_with_reservation(
    evidence: CertificateEvidence,
    reserve_identity: impl FnOnce(usize) -> Option<IdentityReservation>,
) -> Result<CertificateExpiry, CertificateEvidenceError> {
    let CertificateEvidence {
        certificate_id,
        not_after,
        source,
    } = evidence;
    let capacity = certificate_id.capacity();
    let observed = not_after.map(|timestamp| observe_rfc3339_utc_nanos(&timestamp));
    retain_expiry_from_utc_nanos(certificate_id, source, observed, capacity, reserve_identity)
}

#[cfg_attr(flux, flux::sig(
    fn(Option<Result<i128[@nanos], InstantError>[@valid]>[@present])
        -> Option<Result<i64[nanos / 1_000_000], CertificateEvidenceError[4]>[
            valid && 0 <= nanos && nanos % 1_000_000 == 0
                && nanos / 1_000_000 <= 9_223_372_036_854_775_807
        ]>[present]
))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(normalized => ensures
    normalized == observed_epoch_millis(observed),
    normalized matches Some(Ok(millis)) ==> 0 <= millis,
))]
fn normalize_observed_expiry(
    observed: Option<Result<i128, InstantError>>,
) -> Option<Result<i64, CertificateEvidenceError>> {
    match observed {
        None => None,
        Some(Err(_)) => Some(Err(CertificateEvidenceError::InvalidTimestamp)),
        Some(Ok(nanos)) => match decision::exact_epoch_millis(nanos) {
            Some(millis) => Some(Ok(millis)),
            None => Some(Err(CertificateEvidenceError::InvalidTimestamp)),
        },
    }
}

#[cfg_attr(flux, flux::sig(
    fn<F>(String, CertificateExpirySource,
        Option<Result<i128[@nanos], InstantError>[@valid]>[@present], usize, F)
        -> Result<CertificateExpiry<EpochMillis[nanos / 1_000_000]>[present],
            CertificateEvidenceError{kind:
                if present && (!valid || nanos < 0 || nanos % 1_000_000 != 0
                    || nanos / 1_000_000 > 9_223_372_036_854_775_807) { kind == 4 }
                else { kind == 0 || kind == 1 || kind == 5 }
            }>{ok: ok => (!present || (valid && 0 <= nanos && nanos % 1_000_000 == 0
                && nanos / 1_000_000 <= 9_223_372_036_854_775_807))}
))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires
        capacity > MAX_SOURCE_ID_BYTES && (expiry_record_result(
            certificate_id, source, observed_expiry(observed_epoch_millis(observed)),
            MAX_SOURCE_ID_BYTES,
        ) is Ok) ==> reserve.requires((encode_utf8(certificate_id@).len() as usize,)),
    ensures
        retained_expiry_result(certificate_id, source, observed, capacity, reserve, result),
        match result {
            Ok(record) => 0 < encode_utf8(record.certificate_id@).len() <= MAX_SOURCE_ID_BYTES
                && 0 < encode_utf8(record.source.identity()).len() <= MAX_SOURCE_ID_BYTES,
            Err(_) => true,
        },
))]
fn retain_expiry_from_utc_nanos<F: FnOnce(usize) -> Option<IdentityReservation>>(
    certificate_id: String,
    source: CertificateExpirySource,
    observed: Option<Result<i128, InstantError>>,
    capacity: usize,
    reserve: F,
) -> Result<CertificateExpiry, CertificateEvidenceError> {
    let normalized = normalize_observed_expiry(observed);
    let CertificateExpiry {
        certificate_id: inner_certificate_id,
        expiry,
        source: inner_source,
    } = expiry_from_observation(certificate_id, source, normalized, MAX_SOURCE_ID_BYTES)?;
    let resolved_certificate_id = compact_identity(inner_certificate_id, capacity, reserve)?;
    let inner_expiry = match expiry {
        Expiry::Unknown => Expiry::Unknown,
        Expiry::Known(millis) => Expiry::Known(construct_epoch_millis(millis)?),
    };
    Ok(CertificateExpiry {
        certificate_id: resolved_certificate_id,
        expiry: inner_expiry,
        source: inner_source,
    })
}

pub fn parse_certificate_expiries(
    rows: Vec<CertificateEvidence>,
) -> Result<Vec<CertificateExpiry>, CertificateBatchError> {
    parse_certificate_expiries_with_reservations(rows, |count| count, reserve_identity_storage)
}

fn parse_certificate_expiries_with_reservations(
    rows: Vec<CertificateEvidence>,
    batch_reservation_count: impl FnOnce(usize) -> usize,
    mut reserve_identity: impl FnMut(usize) -> Option<IdentityReservation>,
) -> Result<Vec<CertificateExpiry>, CertificateBatchError> {
    let count = rows.len();
    if count > MAX_CERTIFICATE_BATCH_RECORDS {
        return Err(CertificateBatchError::TooMany);
    }

    let mut expiries = Vec::new();
    expiries
        .try_reserve_exact(batch_reservation_count(count))
        .map_err(|_| CertificateBatchError::Allocation)?;
    for (index, row) in rows.into_iter().enumerate() {
        let expiry = parse_certificate_expiry_with_reservation(row, &mut reserve_identity)
            .map_err(|source| match source {
                CertificateEvidenceError::Allocation => CertificateBatchError::Allocation,
                matched_source @ (CertificateEvidenceError::EmptyIdentity
                | CertificateEvidenceError::IdentityTooLong
                | CertificateEvidenceError::EmptySource
                | CertificateEvidenceError::SourceTooLong
                | CertificateEvidenceError::InvalidTimestamp) => CertificateBatchError::Invalid {
                    index,
                    source: matched_source,
                },
            })?;
        expiries.push(expiry);
    }
    Ok(expiries)
}

#[cfg(test)]
#[test]
fn oversized_identity_reservation_failure_is_reported() -> Result<(), CertificateEvidenceError> {
    const OVERSIZED: usize = MAX_SOURCE_ID_BYTES + 1;
    let fail_reservation = |_| reserve_identity_storage(usize::MAX);
    let mut source_id = String::with_capacity(OVERSIZED);
    source_id.push_str("source");
    let capacity = source_id.capacity();
    assert_eq!(
        CertificateExpirySource::new_with_capacity(source_id, capacity, fail_reservation),
        Err(CertificateEvidenceError::Allocation),
    );

    let source = CertificateExpirySource::new(String::from("source"))?;
    let mut certificate_id = String::with_capacity(OVERSIZED);
    certificate_id.push_str("cert");
    let next_capacity = certificate_id.capacity();
    let observed = observe_rfc3339_utc_nanos("1970-01-01T00:00:00.125Z");
    assert_eq!(
        retain_expiry_from_utc_nanos(
            certificate_id,
            source,
            Some(observed),
            next_capacity,
            fail_reservation,
        ),
        Err(CertificateEvidenceError::Allocation),
    );

    for bytes in [0, OVERSIZED] {
        let reserved =
            reserve_identity_storage(bytes).ok_or(CertificateEvidenceError::Allocation)?;
        let mut identity = String::with_capacity(OVERSIZED);
        identity.push_str("cert");
        let reserved_capacity = identity.capacity();
        assert_eq!(
            compact_identity(identity, reserved_capacity, |_| Some(reserved)),
            Err(CertificateEvidenceError::Allocation),
        );
    }
    Ok(())
}

#[cfg(kani)]
mod verification {
    use super::{
        CertificateEvidence, CertificateEvidenceError, CertificateExpirySource,
        CertificateExpiryValue, InstantError, MAX_SOURCE_ID_BYTES, construct_epoch_millis,
        parse_certificate_expiry, reserve_identity_storage, retain_expiry_from_utc_nanos,
    };
    use inventory_core::inventory::EpochMillis;

    fn timestamp_with_length(length: usize) -> String {
        let mut timestamp = String::from("2031-04-05T12:00:00.");
        timestamp.push_str(&"0".repeat(length - timestamp.len() - 1));
        timestamp.push('Z');
        timestamp
    }

    #[kani::proof]
    fn epoch_millis_constructor_observation_preserves_the_exact_value() {
        let expected: i64 = kani::any();
        let result = construct_epoch_millis(expected);
        kani::cover!(expected == i64::MIN);
        kani::cover!(expected == -1);
        kani::cover!(expected == 0);
        kani::cover!(expected == i64::MAX);
        if expected < 0 {
            assert_eq!(result, Err(CertificateEvidenceError::InvalidTimestamp));
        } else {
            assert_eq!(result.map(EpochMillis::value), Ok(expected));
        }
    }

    #[kani::proof]
    fn invalid_utc_observations_are_rejected_before_identity_validation() {
        let case: u8 = kani::any();
        let observed = match case {
            0 => Err(InstantError::Invalid),
            1 => Ok(1),
            2 => Ok(-1_000_000),
            _ => Ok(9_223_372_036_854_775_808_000_000),
        };
        kani::cover!(case == 0);
        kani::cover!(case == 1);
        kani::cover!(case == 2);
        kani::cover!(case > 2);
        let empty_identity: bool = kani::any();
        kani::cover!(empty_identity);
        kani::cover!(!empty_identity);
        let certificate_id = if empty_identity {
            String::new()
        } else {
            String::from("cert-1")
        };
        let source =
            CertificateExpirySource::new(String::from("source")).expect("valid certificate source");
        let capacity = certificate_id.capacity();
        assert_eq!(
            retain_expiry_from_utc_nanos(
                certificate_id,
                source,
                Some(observed),
                capacity,
                reserve_identity_storage,
            ),
            Err(CertificateEvidenceError::InvalidTimestamp)
        );
    }

    #[kani::proof]
    fn expiry_source_constructor_enforces_nonempty_bounded_identity() {
        let empty = CertificateExpirySource::new(String::new());
        assert_eq!(empty, Err(CertificateEvidenceError::EmptySource));

        let maximum = CertificateExpirySource::new(String::from("x").repeat(MAX_SOURCE_ID_BYTES));
        assert!(maximum.is_ok());

        let over_limit =
            CertificateExpirySource::new(String::from("x").repeat(MAX_SOURCE_ID_BYTES + 1));
        assert_eq!(over_limit, Err(CertificateEvidenceError::SourceTooLong));
    }

    #[kani::proof]
    fn missing_and_adjacent_empty_expiry_are_distinct() {
        let missing = parse_certificate_expiry(CertificateEvidence {
            certificate_id: String::from("cert-1"),
            not_after: None,
            source: CertificateExpirySource::new(String::from("source"))
                .expect("valid certificate source"),
        });
        assert_eq!(
            missing.map(|expiry| expiry.expiry()),
            Ok(CertificateExpiryValue::Unknown)
        );

        let empty = parse_certificate_expiry(CertificateEvidence {
            certificate_id: String::from("cert-1"),
            not_after: Some(String::new()),
            source: CertificateExpirySource::new(String::from("source"))
                .expect("valid certificate source"),
        });
        assert_eq!(empty, Err(CertificateEvidenceError::InvalidTimestamp));
    }

    #[kani::proof]
    fn bounded_symbolic_certificate_expiry_preserves_adjacent_values_and_rejects_invalid() {
        let case: u8 = kani::any();
        let not_after = match case {
            0 => None,
            1 => Some(String::from("2031-04-05T12:00:00.125Z")),
            2 => Some(String::from("2031-04-05T00:30:00+01:00")),
            3 => Some(String::from("2016-12-31T23:59:60Z")),
            4 => Some(String::from("2031-02-30T00:00:00Z")),
            5 => Some(String::from("2031-04-05T12:00:00.1234Z")),
            6 => Some(String::new()),
            7 => Some(String::from("1969-12-31T23:59:59.999Z")),
            8 => Some(String::from("1970-01-01T00:00:00Z")),
            9 => Some(timestamp_with_length(256)),
            10 => Some(timestamp_with_length(257)),
            11 => Some(String::from("9999-12-31T23:00:00-01:00")),
            12 => Some(String::from("2016-12-31T23:59:59.999Z")),
            13 => Some(String::from("2017-01-01T00:00:00Z")),
            14 => Some(String::from("2031-04-05T12:00:60Z")),
            _ => Some(String::new()),
        };
        let result = parse_certificate_expiry(CertificateEvidence {
            certificate_id: String::from("cert-1"),
            not_after,
            source: CertificateExpirySource::new(String::from("source"))
                .expect("valid certificate source"),
        });

        kani::cover!(case == 0);
        kani::cover!(case == 1);
        kani::cover!(case == 2);
        kani::cover!(case == 3);
        kani::cover!(case == 4);
        kani::cover!(case == 5);
        kani::cover!(case == 6);
        kani::cover!(case == 7);
        kani::cover!(case == 8);
        kani::cover!(case == 9);
        kani::cover!(case == 10);
        kani::cover!(case == 11);
        kani::cover!(case == 12);
        kani::cover!(case == 13);
        kani::cover!(case == 14);
        kani::cover!(case > 14);
        let expected = match case {
            0 => Ok(None),
            1 => Ok(Some(1_933_156_800_125)),
            2 => Ok(Some(1_933_111_800_000)),
            8 => Ok(Some(0)),
            9 => Ok(Some(1_933_156_800_000)),
            11 => Ok(Some(253_402_300_800_000)),
            12 => Ok(Some(1_483_228_799_999)),
            13 => Ok(Some(1_483_228_800_000)),
            _ => Err(CertificateEvidenceError::InvalidTimestamp),
        };
        let observed = result.map(|expiry| match expiry.expiry() {
            CertificateExpiryValue::Unknown => None,
            CertificateExpiryValue::Known(instant) => Some(instant.value()),
        });
        assert_eq!(observed, expected);
    }

    #[kani::proof]
    fn bounded_symbolic_epoch_fraction_digit_distinguishes_known_from_invalid() {
        let suffix: u8 = kani::any();
        let mut timestamp = String::from("1970-01-01T00:00:00.00");
        timestamp.push(char::from(suffix));
        timestamp.push('Z');
        let result = parse_certificate_expiry(CertificateEvidence {
            certificate_id: String::from("cert-1"),
            not_after: Some(timestamp),
            source: CertificateExpirySource::new(String::from("source"))
                .expect("valid certificate source"),
        });

        kani::cover!(suffix == b'0');
        kani::cover!(suffix == b'9');
        kani::cover!(suffix == b'x');
        kani::cover!(suffix == 255);
        match suffix {
            b'0'..=b'9' => assert_eq!(
                result.map(|expiry| expiry.expiry()),
                Ok(CertificateExpiryValue::Known(
                    EpochMillis::new(i64::from(suffix - b'0')).expect("epoch fraction in range")
                ))
            ),
            _ => assert_eq!(result, Err(CertificateEvidenceError::InvalidTimestamp)),
        }
    }

    #[kani::proof]
    fn invalid_expiry_immediately_after_valid_expiry_has_no_success_value() {
        let valid = parse_certificate_expiry(CertificateEvidence {
            certificate_id: String::from("cert-1"),
            not_after: Some(String::from("2031-04-05T12:00:00.125Z")),
            source: CertificateExpirySource::new(String::from("source"))
                .expect("valid certificate source"),
        });
        kani::cover!(valid.is_ok(), "valid expiry precedes rejected expiry");
        assert_eq!(
            valid.map(|expiry| expiry.expiry()),
            Ok(CertificateExpiryValue::Known(
                EpochMillis::new(1_933_156_800_125).expect("valid epoch")
            ))
        );

        let invalid = parse_certificate_expiry(CertificateEvidence {
            certificate_id: String::from("cert-1"),
            not_after: Some(String::from("2031-02-30T00:00:00Z")),
            source: CertificateExpirySource::new(String::from("source"))
                .expect("valid certificate source"),
        });
        kani::cover!(invalid.is_err(), "invalid expiry follows valid expiry");
        assert_eq!(invalid, Err(CertificateEvidenceError::InvalidTimestamp));
    }

    #[kani::proof]
    fn bounded_valid_expiry_preserves_certificate_and_instant() {
        let result = parse_certificate_expiry(CertificateEvidence {
            certificate_id: String::from("cert-1"),
            not_after: Some(String::from("2031-04-05T12:00:00.125Z")),
            source: CertificateExpirySource::new(String::from("acm:certificate:cert-1"))
                .expect("valid certificate source"),
        });

        kani::cover!(result.is_ok(), "bounded valid expiry reachable");
        match result {
            Ok(expiry) => {
                let id = expiry.certificate_id().as_bytes();
                assert_eq!(id.len(), 6);
                for (index, byte) in b"cert-1".iter().enumerate() {
                    assert_eq!(id.get(index), Some(byte));
                }
                assert_eq!(
                    expiry.expiry(),
                    CertificateExpiryValue::Known(
                        EpochMillis::new(1_933_156_800_125).expect("valid epoch")
                    )
                );
            }
            Err(_) => assert!(false),
        }
    }

    #[kani::proof]
    fn missing_not_after_remains_unknown() {
        let result = parse_certificate_expiry(CertificateEvidence {
            certificate_id: String::from("cert-1"),
            not_after: None,
            source: CertificateExpirySource::new(String::from("acm:certificate:cert-1"))
                .expect("valid certificate source"),
        });
        kani::cover!(result.is_ok(), "missing expiry record reachable");
        match result {
            Ok(expiry) => {
                assert_eq!(expiry.expiry(), CertificateExpiryValue::Unknown);
            }
            Err(_) => assert!(false),
        }
    }

    #[kani::proof]
    fn malformed_not_after_is_rejected_without_expiry() {
        let result = parse_certificate_expiry(CertificateEvidence {
            certificate_id: String::from("cert-1"),
            not_after: Some(String::from("2031-02-30T00:00:00Z")),
            source: CertificateExpirySource::new(String::from("acm:certificate:cert-1"))
                .expect("valid certificate source"),
        });
        kani::cover!(result.is_err(), "malformed expiry record rejected");
        assert_eq!(result, Err(CertificateEvidenceError::InvalidTimestamp));
    }
    #[kani::proof]
    fn precision_beyond_milliseconds_is_rejected() {
        let result = parse_certificate_expiry(CertificateEvidence {
            certificate_id: String::from("cert-1"),
            not_after: Some(String::from("2031-04-05T12:00:00.1234Z")),
            source: CertificateExpirySource::new(String::from("acm:certificate:cert-1"))
                .expect("valid certificate source"),
        });
        kani::cover!(result.is_err(), "sub-millisecond expiry rejected");
        assert_eq!(result, Err(CertificateEvidenceError::InvalidTimestamp));
    }

    #[kani::proof]
    fn maximum_calendar_expiry_then_out_of_range_has_no_stale_publication() {
        let accepted = parse_certificate_expiry(CertificateEvidence {
            certificate_id: String::from("cert-1"),
            not_after: Some(String::from("9999-12-31T23:59:59.999Z")),
            source: CertificateExpirySource::new(String::from("acm:certificate:cert-1"))
                .expect("valid certificate source"),
        });
        kani::cover!(
            accepted.is_ok(),
            "upper supported calendar instant accepted"
        );
        assert_eq!(
            accepted.map(|expiry| expiry.expiry()),
            Ok(CertificateExpiryValue::Known(
                EpochMillis::new(253_402_300_799_999).expect("valid epoch")
            ))
        );

        let rejected = parse_certificate_expiry(CertificateEvidence {
            certificate_id: String::from("cert-1"),
            not_after: Some(String::from("10000-01-01T00:00:00Z")),
            source: CertificateExpirySource::new(String::from("acm:certificate:cert-1"))
                .expect("valid certificate source"),
        });
        kani::cover!(rejected.is_err(), "out-of-range calendar instant rejected");
        assert_eq!(rejected, Err(CertificateEvidenceError::InvalidTimestamp));
    }
}
