use crate::ops::certificate_expiry::CertificateExpiry;
use crate::ops::maintenance_calendar::MAX_CALENDAR_ENTRIES;
use inventory_core::inventory::{EpochMillis, ScopeOutcome};
use thiserror::Error;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(flux)]
extern crate flux_core;

mod decision;
#[cfg(test)]
mod tests;

pub const MAX_CERTIFICATE_HORIZON_RECORDS: usize = MAX_CALENDAR_ENTRIES;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(state: int))]
pub enum CertificateHorizonConclusion {
    #[cfg_attr(flux, flux::variant(CertificateHorizonConclusion[0]))]
    Clear,
    #[cfg_attr(flux, flux::variant(CertificateHorizonConclusion[1]))]
    Findings,
    #[cfg_attr(flux, flux::variant(CertificateHorizonConclusion[2]))]
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(remaining: int))]
pub struct CertificateHorizonFlag<'a> {
    certificate: &'a CertificateExpiry,
    #[cfg_attr(flux, flux::field(i64[remaining]))]
    remaining_millis: i64,
}

impl<'a> CertificateHorizonFlag<'a> {
    #[cfg_attr(flux, flux::sig(fn(this: &Self[@remaining]) -> &'a CertificateExpiry))]
    #[must_use]
    pub const fn certificate(&self) -> &'a CertificateExpiry {
        self.certificate
    }

    #[cfg_attr(flux, flux::sig(fn(this: &Self[@remaining]) -> i64[remaining]))]
    #[must_use]
    pub const fn remaining_millis(&self) -> i64 {
        self.remaining_millis
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(state: int, flagged_count: int, unknown_count: int))]
#[cfg_attr(flux, flux::invariant(0 <= state && state <= 2))]
#[cfg_attr(flux, flux::invariant(state == 0 ==> flagged_count == 0 && unknown_count == 0 && coverage == ScopeOutcome::Complete))]
#[cfg_attr(flux, flux::invariant(state == 1 ==> flagged_count > 0 && unknown_count == 0 && coverage == ScopeOutcome::Complete))]
#[cfg_attr(flux, flux::invariant(state == 2 ==> unknown_count > 0 || coverage != ScopeOutcome::Complete))]
pub struct CertificateHorizonAssessment<'a> {
    #[cfg_attr(flux, flux::field(CertificateHorizonConclusion[state]))]
    conclusion: CertificateHorizonConclusion,
    coverage: ScopeOutcome,
    #[cfg_attr(flux, flux::field(Vec<CertificateHorizonFlag<'a>>[flagged_count]))]
    flagged: Vec<CertificateHorizonFlag<'a>>,
    #[cfg_attr(flux, flux::field(Vec<&'a CertificateExpiry>[unknown_count]))]
    unknown: Vec<&'a CertificateExpiry>,
}

impl<'a> CertificateHorizonAssessment<'a> {
    #[cfg_attr(flux, flux::sig(fn(this: &Self[@state, @flagged_count, @unknown_count]) -> CertificateHorizonConclusion[state]))]
    #[must_use]
    pub const fn conclusion(&self) -> CertificateHorizonConclusion {
        self.conclusion
    }

    #[cfg_attr(flux, flux::sig(fn(this: &Self[@state, @flagged_count, @unknown_count]) -> ScopeOutcome))]
    #[must_use]
    pub const fn coverage(&self) -> ScopeOutcome {
        self.coverage
    }

    #[cfg_attr(flux, flux::sig(fn(this: &Self[@state, @flagged_count, @unknown_count]) -> &[CertificateHorizonFlag<'a>][flagged_count]))]
    #[must_use]
    pub fn flagged(&self) -> &[CertificateHorizonFlag<'a>] {
        &self.flagged
    }

    #[cfg_attr(flux, flux::sig(fn(this: &Self[@state, @flagged_count, @unknown_count]) -> &[&'a CertificateExpiry][unknown_count]))]
    #[must_use]
    pub fn unknown(&self) -> &[&'a CertificateExpiry] {
        &self.unknown
    }
}

#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum CertificateHorizonError {
    #[error("certificate horizon must be non-negative milliseconds")]
    InvalidHorizon,
    #[error("certificate horizon inputs exceed the bounded assessment limit")]
    InputLimitExceeded,
    #[error("certificate horizon result allocation failed")]
    Allocation,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires horizon_millis >= 0, ensures
    match result {
        Ok(assessment) => assessment.coverage == coverage
            && assessment.conclusion == decision::conclusion(
                assessment.flagged.len() > 0,
                assessment.unknown.len() > 0,
                coverage == ScopeOutcome::Complete,
            )
            && (assessment.conclusion == CertificateHorizonConclusion::Clear
                ==> coverage == ScopeOutcome::Complete
                    && assessment.flagged.len() == 0
                    && assessment.unknown.len() == 0)
            && (assessment.conclusion == CertificateHorizonConclusion::Findings
                ==> coverage == ScopeOutcome::Complete
                    && assessment.flagged.len() > 0
                    && assessment.unknown.len() == 0)
            && (assessment.conclusion == CertificateHorizonConclusion::Unknown
                ==> assessment.unknown.len() > 0 || coverage != ScopeOutcome::Complete)
            && forall|i: int| 0 <= i < certificates@.len() ==>
                match decision::classify_expiry(
                    certificates@[i].expiry(),
                    as_of,
                    horizon_millis,
                ) {
                    decision::CertificateHorizonState::Flagged { remaining_millis } =>
                        exists|j: int| 0 <= j < assessment.flagged@.len()
                            && match assessment.flagged.get(j) {
                                Some(flag) => flag.certificate == &certificates@[i]
                                    && flag.remaining_millis == remaining_millis,
                                None => false,
                            },
                    decision::CertificateHorizonState::OutsideHorizon => true,
                    decision::CertificateHorizonState::Unknown =>
                        exists|j: int| 0 <= j < assessment.unknown@.len()
                            && match assessment.unknown.get(j) {
                                Some(item) => *item == &certificates@[i],
                                None => false,
                            },
                }
            && forall|j: int| 0 <= j < assessment.flagged@.len() ==>
                exists|i: int| 0 <= i < certificates@.len()
                    && match assessment.flagged.get(j) {
                        Some(flag) => flag.certificate == &certificates@[i]
                            && match decision::classify_expiry(
                                certificates@[i].expiry(),
                                as_of,
                                horizon_millis,
                            ) {
                                decision::CertificateHorizonState::Flagged { remaining_millis } =>
                                    flag.remaining_millis == remaining_millis,
                                _ => false,
                            },
                        None => false,
                    }
            && forall|j: int| 0 <= j < assessment.unknown@.len() ==>
                exists|i: int| 0 <= i < certificates@.len()
                    && match assessment.unknown.get(j) {
                        Some(item) => *item == &certificates@[i],
                        None => false,
                    }
                    && decision::classify_expiry(
                        certificates@[i].expiry(),
                        as_of,
                        horizon_millis,
                    ) == decision::CertificateHorizonState::Unknown
            && forall|i: int| 0 <= i < assessment.flagged@.len() ==>
                match assessment.flagged.get(i) {
                    Some(flag) => flag.remaining_millis as int >= 0
                        && flag.remaining_millis as int <= horizon_millis,
                    None => false,
                },
        Err(CertificateHorizonError::InvalidHorizon) => horizon_millis < 0,
        Err(CertificateHorizonError::InputLimitExceeded) =>
            certificates@.len() > MAX_CERTIFICATE_HORIZON_RECORDS,
        Err(CertificateHorizonError::Allocation) => true,
    },
))]
#[cfg_attr(flux, flux::sig(fn(
    certificates: &[CertificateExpiry],
    as_of: EpochMillis,
    horizon_millis: i64{v: 0 <= v},
    coverage: ScopeOutcome,
) -> Result<CertificateHorizonAssessment, CertificateHorizonError>))]
pub fn assess_certificate_horizon<'a>(
    certificates: &'a [CertificateExpiry],
    as_of: EpochMillis,
    horizon_millis: i64,
    coverage: ScopeOutcome,
) -> Result<CertificateHorizonAssessment<'a>, CertificateHorizonError> {
    if horizon_millis < 0 {
        return Err(CertificateHorizonError::InvalidHorizon);
    }
    if certificates.len() > MAX_CERTIFICATE_HORIZON_RECORDS {
        return Err(CertificateHorizonError::InputLimitExceeded);
    }

    let mut flagged = Vec::new();
    let mut unknown = Vec::new();
    #[cfg(inventory_verus)]
    let len = certificates.len();
    #[cfg(inventory_verus)]
    let mut index = 0usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant index <= len, len == certificates@.len(),
            len <= MAX_CERTIFICATE_HORIZON_RECORDS, horizon_millis >= 0,
            forall|i: int| 0 <= i < index ==> match decision::classify_expiry(
                certificates@[i].expiry(), as_of, horizon_millis,
            ) {
                decision::CertificateHorizonState::Flagged { remaining_millis } =>
                    exists|j: int| 0 <= j < flagged@.len()
                        && match flagged.get(j) {
                            Some(flag) => flag.certificate == &certificates@[i]
                                && flag.remaining_millis == remaining_millis,
                            None => false,
                        },
                decision::CertificateHorizonState::OutsideHorizon => true,
                decision::CertificateHorizonState::Unknown =>
                    exists|j: int| 0 <= j < unknown@.len()
                        && match unknown.get(j) {
                            Some(item) => *item == &certificates@[i],
                            None => false,
                        },
            },
            forall|j: int| 0 <= j < flagged@.len() ==>
                exists|i: int| 0 <= i < index
                    && match flagged.get(j) {
                        Some(flag) => flag.certificate == &certificates@[i]
                            && match decision::classify_expiry(
                                certificates@[i].expiry(), as_of, horizon_millis,
                            ) {
                                decision::CertificateHorizonState::Flagged { remaining_millis } =>
                                    flag.remaining_millis == remaining_millis,
                                _ => false,
                            },
                        None => false,
                    },
            forall|j: int| 0 <= j < unknown@.len() ==>
                exists|i: int| 0 <= i < index
                    && match unknown.get(j) {
                        Some(item) => *item == &certificates@[i],
                        None => false,
                    }
                    && decision::classify_expiry(
                        certificates@[i].expiry(), as_of, horizon_millis,
                    ) == decision::CertificateHorizonState::Unknown,
        decreases len - index,
    ))]
    for certificate in certificates {
        match decision::classify_expiry(certificate.expiry(), as_of, horizon_millis) {
            decision::CertificateHorizonState::Flagged { remaining_millis } => {
                flagged
                    .try_reserve(1)
                    .map_err(|_| CertificateHorizonError::Allocation)?;
                flagged.push(CertificateHorizonFlag {
                    certificate,
                    remaining_millis,
                });
            }
            decision::CertificateHorizonState::OutsideHorizon => {}
            decision::CertificateHorizonState::Unknown => {
                unknown
                    .try_reserve(1)
                    .map_err(|_| CertificateHorizonError::Allocation)?;
                unknown.push(certificate);
            }
        }
        #[cfg(inventory_verus)]
        {
            index += 1;
        }
    }

    let conclusion = decision::conclusion(
        !flagged.is_empty(),
        !unknown.is_empty(),
        coverage == ScopeOutcome::Complete,
    );
    Ok(CertificateHorizonAssessment {
        conclusion,
        coverage,
        flagged,
        unknown,
    })
}
