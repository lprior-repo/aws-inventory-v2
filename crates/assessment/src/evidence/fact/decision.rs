#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(flux)]
extern crate flux_core;

#[cfg(inventory_verus)]
use vstd::prelude::*;

macro_rules! fact_codes {
    ($($item:item)*) => {
        $(
            #[cfg(inventory_verus)]
            verus! { $item }
            #[cfg(not(inventory_verus))]
            $item
        )*
    };
}

fact_codes! {
pub const BASIS_ABSENT: u8 = 0;
pub const BASIS_KNOWN_ZERO: u8 = 1;
pub const BASIS_GROSS: u8 = 2;
pub const BASIS_INCREMENTAL: u8 = 3;
pub const BASIS_UNCERTAIN: u8 = 4;

pub const COVERAGE_FRESH: u8 = 0;
pub const COVERAGE_STALE: u8 = 1;
pub const COVERAGE_PARTIAL: u8 = 2;
pub const COVERAGE_NO_COVERAGE: u8 = 3;
pub const COVERAGE_UNREADABLE: u8 = 4;

pub const REASON_FIELD_ABSENT: u8 = 0;
pub const REASON_PARTIAL_COVERAGE: u8 = 1;
pub const REASON_STALE_WINDOW: u8 = 2;
pub const REASON_SOURCE_UNREADABLE: u8 = 3;
pub const REASON_RULE_VERSION_MISMATCH: u8 = 4;
pub const REASON_SUPPRESSION_EXPIRED: u8 = 5;
pub const REASON_NONE: u8 = 6;

pub const MAX_CONFIDENCE_PERMILLE: u16 = 1000;
}

include!("identity.rs");

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CoverageClass {
    Fresh,
    Stale,
    Partial,
    NoCoverage,
    Unreadable,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ReasonCode {
    FieldAbsent,
    PartialCoverage,
    StaleWindow,
    SourceUnreadable,
    RuleVersionMismatch,
    SuppressionExpired,
    None,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NextAction {
    Assess,
    Refresh,
    CollectMissing,
    RestoreAccess,
    ReviewRule,
    ReviewSuppression,
    ReviewEligibility,
    ResolveScope,
}

#[cfg_attr(
    flux,
    flux::sig(fn(coverage_class: CoverageClass, reason_code: ReasonCode, basis: AmountBasis) -> NextAction)
)]
#[cfg_attr(
    inventory_verus,
    verus_spec(next_action => ensures
        match next_action {
            NextAction::ReviewEligibility | NextAction::ResolveScope => false,
            NextAction::RestoreAccess =>
                coverage_class == CoverageClass::Unreadable,
            NextAction::ReviewRule =>
                coverage_class != CoverageClass::Unreadable
                    && reason_code == ReasonCode::RuleVersionMismatch,
            NextAction::ReviewSuppression =>
                coverage_class != CoverageClass::Unreadable
                    && reason_code != ReasonCode::RuleVersionMismatch
                    && reason_code == ReasonCode::SuppressionExpired,
            NextAction::Refresh =>
                coverage_class != CoverageClass::Unreadable
                    && reason_code != ReasonCode::RuleVersionMismatch
                    && reason_code != ReasonCode::SuppressionExpired
                    && coverage_class == CoverageClass::Stale,
            NextAction::CollectMissing =>
                coverage_class != CoverageClass::Unreadable
                    && reason_code != ReasonCode::RuleVersionMismatch
                    && reason_code != ReasonCode::SuppressionExpired
                    && coverage_class != CoverageClass::Stale
                    && (coverage_class == CoverageClass::Partial
                        || coverage_class == CoverageClass::NoCoverage
                        || basis is Uncertain || basis is Absent || basis is Incremental),
            NextAction::Assess =>
                (basis is Gross || basis is KnownZero) &&
                coverage_class != CoverageClass::Unreadable
                    && reason_code != ReasonCode::RuleVersionMismatch
                    && reason_code != ReasonCode::SuppressionExpired
                    && coverage_class != CoverageClass::Stale
                    && coverage_class != CoverageClass::Partial
                    && coverage_class != CoverageClass::NoCoverage,
        },
    )
)]
pub fn next_action(
    coverage_class: CoverageClass,
    reason_code: ReasonCode,
    basis: AmountBasis,
) -> NextAction {
    match (coverage_class, reason_code) {
        (CoverageClass::Unreadable, _) => NextAction::RestoreAccess,
        (_, ReasonCode::RuleVersionMismatch) => NextAction::ReviewRule,
        (_, ReasonCode::SuppressionExpired) => NextAction::ReviewSuppression,
        (CoverageClass::Stale, _) => NextAction::Refresh,
        (CoverageClass::Partial | CoverageClass::NoCoverage, _) => NextAction::CollectMissing,
        (CoverageClass::Fresh, _) => match basis {
            AmountBasis::Gross { .. } | AmountBasis::KnownZero => NextAction::Assess,
            AmountBasis::Absent
            | AmountBasis::Uncertain { .. }
            | AmountBasis::Incremental { .. } => NextAction::CollectMissing,
        },
    }
}

#[cfg_attr(inventory_verus, verus_spec(review => ensures
    review == (reason == ReasonCode::RuleVersionMismatch || reason == ReasonCode::SuppressionExpired),
))]
fn requires_review(reason: ReasonCode) -> bool {
    matches!(
        reason,
        ReasonCode::RuleVersionMismatch | ReasonCode::SuppressionExpired
    )
}

#[cfg_attr(inventory_verus, verus_spec(same => ensures same == (left == right),))]
fn same_reason(left: ReasonCode, right: ReasonCode) -> bool {
    matches!(
        (left, right),
        (ReasonCode::None, ReasonCode::None)
            | (ReasonCode::StaleWindow, ReasonCode::StaleWindow)
            | (ReasonCode::PartialCoverage, ReasonCode::PartialCoverage)
            | (ReasonCode::FieldAbsent, ReasonCode::FieldAbsent)
            | (ReasonCode::SourceUnreadable, ReasonCode::SourceUnreadable)
            | (
                ReasonCode::RuleVersionMismatch,
                ReasonCode::RuleVersionMismatch
            )
            | (
                ReasonCode::SuppressionExpired,
                ReasonCode::SuppressionExpired
            )
    )
}

#[cfg_attr(inventory_verus, verus_spec(replace => ensures
    replace.is_none() == (same_coverage && prior != new
        && (prior == ReasonCode::RuleVersionMismatch || prior == ReasonCode::SuppressionExpired)
        && (new == ReasonCode::RuleVersionMismatch || new == ReasonCode::SuppressionExpired)),
    !same_coverage || prior == new ==> replace == Some(adverse),
    same_coverage && prior != new && replace.is_some() ==>
        replace == Some(new == ReasonCode::RuleVersionMismatch || new == ReasonCode::SuppressionExpired),
))]
pub fn resolve_review(
    same_coverage: bool,
    prior: ReasonCode,
    new: ReasonCode,
    adverse: bool,
) -> Option<bool> {
    if !same_coverage || same_reason(prior, new) {
        return Some(adverse);
    }
    let incoming = requires_review(new);
    if incoming && requires_review(prior) {
        return None;
    }
    Some(incoming)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AmountBasis {
    #[cfg_attr(flux, flux::variant(AmountBasis[BASIS_ABSENT]))]
    Absent,
    #[cfg_attr(flux, flux::variant(AmountBasis[BASIS_KNOWN_ZERO]))]
    KnownZero,
    #[cfg_attr(flux, flux::variant((u64) -> AmountBasis[BASIS_GROSS]))]
    Gross { usd_micros: u64 },
    #[cfg_attr(flux, flux::variant((u64) -> AmountBasis[BASIS_INCREMENTAL]))]
    Incremental { usd_micros: u64 },
    #[cfg_attr(flux, flux::variant((u64) -> AmountBasis[BASIS_UNCERTAIN]))]
    Uncertain { usd_micros: u64 },
}

include!("decision/lookup.rs");

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(basis: int))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Evidence<C> {
    pub(crate) coverage_class: CoverageClass,
    pub(crate) reason_code: ReasonCode,
    pub(crate) observed_at_ms: u64,
    pub(crate) confidence_permille: u16,
    #[cfg_attr(flux, flux::field(AmountBasis[basis]))]
    pub(crate) amount_basis: AmountBasis,
    pub(crate) context: C,
}

#[cfg_attr(inventory_verus, verus_spec(rank => ensures
    (rank == 0) == (class is Fresh),
    (rank == 1) == (class is Partial),
    (rank == 2) == (class is Stale),
    (rank == 3) == (class is Unreadable),
    (rank == 4) == (class is NoCoverage),
))]
pub(crate) fn coverage_rank(class: CoverageClass) -> u8 {
    match class {
        CoverageClass::Fresh => 0,
        CoverageClass::Partial => 1,
        CoverageClass::Stale => 2,
        CoverageClass::Unreadable => 3,
        CoverageClass::NoCoverage => 4,
    }
}

#[cfg_attr(inventory_verus, verus_spec(amount => ensures
    amount == match basis {
        AmountBasis::Gross { usd_micros } | AmountBasis::Incremental { usd_micros }
        | AmountBasis::Uncertain { usd_micros } => usd_micros,
        _ => 0u64,
    },
))]
pub(crate) fn micros(basis: AmountBasis) -> u64 {
    match basis {
        AmountBasis::Gross { usd_micros }
        | AmountBasis::Incremental { usd_micros }
        | AmountBasis::Uncertain { usd_micros } => usd_micros,
        AmountBasis::Absent | AmountBasis::KnownZero => 0,
    }
}

#[cfg_attr(
    flux,
    flux::sig(fn(code: u8) -> bool[code == BASIS_ABSENT])
)]
#[cfg_attr(inventory_verus, verus_spec(absent_code => ensures
    absent_code == (code == BASIS_ABSENT),
))]
pub fn basis_code_is_absent(code: u8) -> bool {
    code == BASIS_ABSENT
}

#[cfg_attr(
    flux,
    flux::sig(fn(code: u8) -> bool[code == BASIS_KNOWN_ZERO])
)]
#[cfg_attr(inventory_verus, verus_spec(known_zero_code => ensures
    known_zero_code == (code == BASIS_KNOWN_ZERO),
))]
pub fn basis_code_is_known_zero(code: u8) -> bool {
    code == BASIS_KNOWN_ZERO
}

#[cfg_attr(flux, flux::sig(fn(basis: AmountBasis[@code]) -> u8[code]))]
#[cfg_attr(inventory_verus, verus_spec(code => ensures
    (code == BASIS_ABSENT) == (basis is Absent),
    (code == BASIS_KNOWN_ZERO) == (basis is KnownZero),
    (code == BASIS_GROSS) == (basis is Gross),
    (code == BASIS_INCREMENTAL) == (basis is Incremental),
    (code == BASIS_UNCERTAIN) == (basis is Uncertain),
))]
pub fn amount_basis_code(basis: AmountBasis) -> u8 {
    match basis {
        AmountBasis::Absent => BASIS_ABSENT,
        AmountBasis::KnownZero => BASIS_KNOWN_ZERO,
        AmountBasis::Gross { .. } => BASIS_GROSS,
        AmountBasis::Incremental { .. } => BASIS_INCREMENTAL,
        AmountBasis::Uncertain { .. } => BASIS_UNCERTAIN,
    }
}

#[cfg_attr(flux, flux::sig(fn(basis: AmountBasis[@code]) -> bool[code == BASIS_ABSENT]))]
#[cfg_attr(inventory_verus, verus_spec(absent => ensures absent == (basis is Absent),))]
pub fn estimate_is_absent(basis: AmountBasis) -> bool {
    basis_code_is_absent(amount_basis_code(basis))
}

#[cfg_attr(flux, flux::sig(fn(basis: AmountBasis[@code]) -> bool[code == BASIS_KNOWN_ZERO]))]
#[cfg_attr(inventory_verus, verus_spec(zero => ensures zero == (basis is KnownZero), basis is Absent ==> !zero,))]
pub fn estimate_is_known_zero(basis: AmountBasis) -> bool {
    basis_code_is_known_zero(amount_basis_code(basis))
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BasisGateDecision {
    Accept { basis: AmountBasis },
    BasisCodeConflict { code: u8 },
}

#[cfg_attr(
    flux,
    flux::sig(fn(code: u8, coverage_code: u8, amount: u64) -> bool[
        code > BASIS_UNCERTAIN
        || (code == BASIS_KNOWN_ZERO && coverage_code != COVERAGE_FRESH)
        || (code == BASIS_ABSENT && coverage_code != COVERAGE_NO_COVERAGE)
        || ((code == BASIS_ABSENT || code == BASIS_KNOWN_ZERO) && amount != 0)
    ])
)]
#[cfg_attr(inventory_verus, verus_spec(conflict => ensures
    conflict == (
        code > BASIS_UNCERTAIN
        || (code == BASIS_KNOWN_ZERO && coverage_code != COVERAGE_FRESH)
        || (code == BASIS_ABSENT && coverage_code != COVERAGE_NO_COVERAGE)
        || ((code == BASIS_ABSENT || code == BASIS_KNOWN_ZERO) && amount != 0)
    ),
))]
pub fn basis_code_conflicts(code: u8, coverage_code: u8, amount: u64) -> bool {
    code > BASIS_UNCERTAIN
        || (code == BASIS_KNOWN_ZERO && coverage_code != COVERAGE_FRESH)
        || (code == BASIS_ABSENT && coverage_code != COVERAGE_NO_COVERAGE)
        || ((code == BASIS_ABSENT || code == BASIS_KNOWN_ZERO) && amount != 0)
}

#[cfg_attr(
    inventory_verus,
    verus_spec(basis_code_gate =>
        ensures match basis_code_gate {
            BasisGateDecision::BasisCodeConflict { code: c } =>
                (code > BASIS_UNCERTAIN || (code == BASIS_KNOWN_ZERO && coverage_code != COVERAGE_FRESH)
                 || (code == BASIS_ABSENT && coverage_code != COVERAGE_NO_COVERAGE)
                 || ((code == BASIS_ABSENT || code == BASIS_KNOWN_ZERO) && amount != 0)) && c == code,
            BasisGateDecision::Accept { basis } =>
                code <= BASIS_UNCERTAIN
                && ((basis is Absent) == (code == BASIS_ABSENT))
                && ((basis is KnownZero) == (code == BASIS_KNOWN_ZERO))
                && (code == BASIS_ABSENT ==> coverage_code == COVERAGE_NO_COVERAGE && amount == 0)
                && (code == BASIS_KNOWN_ZERO ==> coverage_code == COVERAGE_FRESH && amount == 0),
        },
    )
)]
pub fn basis_code_gate(code: u8, coverage_code: u8, amount: u64) -> BasisGateDecision {
    if basis_code_conflicts(code, coverage_code, amount) {
        return BasisGateDecision::BasisCodeConflict { code };
    }

    let basis = match code {
        BASIS_ABSENT => AmountBasis::Absent,
        BASIS_KNOWN_ZERO => AmountBasis::KnownZero,
        BASIS_GROSS => AmountBasis::Gross { usd_micros: amount },
        BASIS_INCREMENTAL => AmountBasis::Incremental { usd_micros: amount },
        _ => AmountBasis::Uncertain { usd_micros: amount },
    };
    BasisGateDecision::Accept { basis }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnvelopeGateDecision {
    Accept,
    ConfidenceOutOfRange { value: u16 },
    EnvelopeInconsistent { basis_code: u8 },
}

#[cfg_attr(
    flux,
    flux::sig(fn(coverage_code: u8, confidence: u16) -> bool[
        confidence > MAX_CONFIDENCE_PERMILLE
        || (coverage_code == COVERAGE_UNREADABLE && confidence >= MAX_CONFIDENCE_PERMILLE)
    ])
)]
#[cfg_attr(inventory_verus, verus_spec(out_of_range => ensures
    out_of_range == (confidence > MAX_CONFIDENCE_PERMILLE
        || (coverage_code == COVERAGE_UNREADABLE && confidence >= MAX_CONFIDENCE_PERMILLE)),
))]
pub fn envelope_confidence_out_of_range(coverage_code: u8, confidence: u16) -> bool {
    confidence > MAX_CONFIDENCE_PERMILLE
        || (coverage_code == COVERAGE_UNREADABLE && confidence >= MAX_CONFIDENCE_PERMILLE)
}

#[cfg_attr(
    flux,
    flux::sig(fn(coverage_code: u8, reason_code: u8, basis_code: u8) -> bool[
        (coverage_code == COVERAGE_NO_COVERAGE && ((reason_code != REASON_FIELD_ABSENT && reason_code != REASON_RULE_VERSION_MISMATCH && reason_code != REASON_SUPPRESSION_EXPIRED) || basis_code != BASIS_ABSENT))
        || (coverage_code == COVERAGE_UNREADABLE && ((reason_code != REASON_SOURCE_UNREADABLE && reason_code != REASON_RULE_VERSION_MISMATCH && reason_code != REASON_SUPPRESSION_EXPIRED) || basis_code != BASIS_UNCERTAIN))
        || (coverage_code == COVERAGE_STALE && reason_code != REASON_STALE_WINDOW && reason_code != REASON_RULE_VERSION_MISMATCH && reason_code != REASON_SUPPRESSION_EXPIRED)
        || (coverage_code == COVERAGE_PARTIAL && reason_code != REASON_PARTIAL_COVERAGE && reason_code != REASON_RULE_VERSION_MISMATCH && reason_code != REASON_SUPPRESSION_EXPIRED)
        || (coverage_code == COVERAGE_FRESH && reason_code != REASON_NONE && reason_code != REASON_RULE_VERSION_MISMATCH && reason_code != REASON_SUPPRESSION_EXPIRED)
        || (basis_code == BASIS_ABSENT && coverage_code != COVERAGE_NO_COVERAGE)
        || (basis_code == BASIS_INCREMENTAL && coverage_code != COVERAGE_PARTIAL)
        || (basis_code == BASIS_KNOWN_ZERO && coverage_code != COVERAGE_FRESH)
    ])
)]
#[cfg_attr(inventory_verus, verus_spec(inconsistent => ensures
    inconsistent == (
        (coverage_code == COVERAGE_NO_COVERAGE && ((reason_code != REASON_FIELD_ABSENT && reason_code != REASON_RULE_VERSION_MISMATCH && reason_code != REASON_SUPPRESSION_EXPIRED) || basis_code != BASIS_ABSENT))
        || (coverage_code == COVERAGE_UNREADABLE && ((reason_code != REASON_SOURCE_UNREADABLE && reason_code != REASON_RULE_VERSION_MISMATCH && reason_code != REASON_SUPPRESSION_EXPIRED) || basis_code != BASIS_UNCERTAIN))
        || (coverage_code == COVERAGE_STALE && reason_code != REASON_STALE_WINDOW && reason_code != REASON_RULE_VERSION_MISMATCH && reason_code != REASON_SUPPRESSION_EXPIRED)
        || (coverage_code == COVERAGE_PARTIAL && reason_code != REASON_PARTIAL_COVERAGE && reason_code != REASON_RULE_VERSION_MISMATCH && reason_code != REASON_SUPPRESSION_EXPIRED)
        || (coverage_code == COVERAGE_FRESH && reason_code != REASON_NONE && reason_code != REASON_RULE_VERSION_MISMATCH && reason_code != REASON_SUPPRESSION_EXPIRED)
        || (basis_code == BASIS_ABSENT && coverage_code != COVERAGE_NO_COVERAGE)
        || (basis_code == BASIS_INCREMENTAL && coverage_code != COVERAGE_PARTIAL)
        || (basis_code == BASIS_KNOWN_ZERO && coverage_code != COVERAGE_FRESH)
    ),
))]
pub fn envelope_is_inconsistent(coverage_code: u8, reason_code: u8, basis_code: u8) -> bool {
    (coverage_code == COVERAGE_NO_COVERAGE
        && ((reason_code != REASON_FIELD_ABSENT
            && reason_code != REASON_RULE_VERSION_MISMATCH
            && reason_code != REASON_SUPPRESSION_EXPIRED)
            || basis_code != BASIS_ABSENT))
        || (coverage_code == COVERAGE_UNREADABLE
            && ((reason_code != REASON_SOURCE_UNREADABLE
                && reason_code != REASON_RULE_VERSION_MISMATCH
                && reason_code != REASON_SUPPRESSION_EXPIRED)
                || basis_code != BASIS_UNCERTAIN))
        || (coverage_code == COVERAGE_STALE
            && reason_code != REASON_STALE_WINDOW
            && reason_code != REASON_RULE_VERSION_MISMATCH
            && reason_code != REASON_SUPPRESSION_EXPIRED)
        || (coverage_code == COVERAGE_PARTIAL
            && reason_code != REASON_PARTIAL_COVERAGE
            && reason_code != REASON_RULE_VERSION_MISMATCH
            && reason_code != REASON_SUPPRESSION_EXPIRED)
        || (coverage_code == COVERAGE_FRESH
            && reason_code != REASON_NONE
            && reason_code != REASON_RULE_VERSION_MISMATCH
            && reason_code != REASON_SUPPRESSION_EXPIRED)
        || (basis_code == BASIS_ABSENT && coverage_code != COVERAGE_NO_COVERAGE)
        || (basis_code == BASIS_INCREMENTAL && coverage_code != COVERAGE_PARTIAL)
        || (basis_code == BASIS_KNOWN_ZERO && coverage_code != COVERAGE_FRESH)
}
#[cfg_attr(
    inventory_verus,
    verus_spec(envelope_gate =>
        ensures match envelope_gate {
            EnvelopeGateDecision::ConfidenceOutOfRange { value: v } =>
                (confidence > MAX_CONFIDENCE_PERMILLE
                    || (confidence <= MAX_CONFIDENCE_PERMILLE
                        && !(
                            (coverage_code == COVERAGE_NO_COVERAGE && ((reason_code != REASON_FIELD_ABSENT && reason_code != REASON_RULE_VERSION_MISMATCH && reason_code != REASON_SUPPRESSION_EXPIRED) || basis_code != BASIS_ABSENT))
                            || (coverage_code == COVERAGE_UNREADABLE && ((reason_code != REASON_SOURCE_UNREADABLE && reason_code != REASON_RULE_VERSION_MISMATCH && reason_code != REASON_SUPPRESSION_EXPIRED) || basis_code != BASIS_UNCERTAIN))
                            || (coverage_code == COVERAGE_STALE && reason_code != REASON_STALE_WINDOW && reason_code != REASON_RULE_VERSION_MISMATCH && reason_code != REASON_SUPPRESSION_EXPIRED)
                            || (coverage_code == COVERAGE_PARTIAL && reason_code != REASON_PARTIAL_COVERAGE && reason_code != REASON_RULE_VERSION_MISMATCH && reason_code != REASON_SUPPRESSION_EXPIRED)
                            || (coverage_code == COVERAGE_FRESH && reason_code != REASON_NONE && reason_code != REASON_RULE_VERSION_MISMATCH && reason_code != REASON_SUPPRESSION_EXPIRED)
                            || (basis_code == BASIS_ABSENT && coverage_code != COVERAGE_NO_COVERAGE)
                            || (basis_code == BASIS_INCREMENTAL && coverage_code != COVERAGE_PARTIAL)
                            || (basis_code == BASIS_KNOWN_ZERO && coverage_code != COVERAGE_FRESH)
                        )
                        && coverage_code == COVERAGE_UNREADABLE && confidence >= MAX_CONFIDENCE_PERMILLE)),
            EnvelopeGateDecision::EnvelopeInconsistent { basis_code: b } =>
                (confidence <= MAX_CONFIDENCE_PERMILLE
                    && ((coverage_code == COVERAGE_NO_COVERAGE && ((reason_code != REASON_FIELD_ABSENT && reason_code != REASON_RULE_VERSION_MISMATCH && reason_code != REASON_SUPPRESSION_EXPIRED) || basis_code != BASIS_ABSENT))
                        || (coverage_code == COVERAGE_UNREADABLE && ((reason_code != REASON_SOURCE_UNREADABLE && reason_code != REASON_RULE_VERSION_MISMATCH && reason_code != REASON_SUPPRESSION_EXPIRED) || basis_code != BASIS_UNCERTAIN))
                        || (coverage_code == COVERAGE_STALE && reason_code != REASON_STALE_WINDOW && reason_code != REASON_RULE_VERSION_MISMATCH && reason_code != REASON_SUPPRESSION_EXPIRED)
                        || (coverage_code == COVERAGE_PARTIAL && reason_code != REASON_PARTIAL_COVERAGE && reason_code != REASON_RULE_VERSION_MISMATCH && reason_code != REASON_SUPPRESSION_EXPIRED)
                        || (coverage_code == COVERAGE_FRESH && reason_code != REASON_NONE && reason_code != REASON_RULE_VERSION_MISMATCH && reason_code != REASON_SUPPRESSION_EXPIRED)
                        || (basis_code == BASIS_ABSENT && coverage_code != COVERAGE_NO_COVERAGE)
                        || (basis_code == BASIS_INCREMENTAL && coverage_code != COVERAGE_PARTIAL)
                        || (basis_code == BASIS_KNOWN_ZERO && coverage_code != COVERAGE_FRESH))),
            EnvelopeGateDecision::Accept =>
                (confidence <= MAX_CONFIDENCE_PERMILLE
                    && !(
                        (coverage_code == COVERAGE_NO_COVERAGE && ((reason_code != REASON_FIELD_ABSENT && reason_code != REASON_RULE_VERSION_MISMATCH && reason_code != REASON_SUPPRESSION_EXPIRED) || basis_code != BASIS_ABSENT))
                        || (coverage_code == COVERAGE_UNREADABLE && ((reason_code != REASON_SOURCE_UNREADABLE && reason_code != REASON_RULE_VERSION_MISMATCH && reason_code != REASON_SUPPRESSION_EXPIRED) || basis_code != BASIS_UNCERTAIN))
                        || (coverage_code == COVERAGE_STALE && reason_code != REASON_STALE_WINDOW && reason_code != REASON_RULE_VERSION_MISMATCH && reason_code != REASON_SUPPRESSION_EXPIRED)
                        || (coverage_code == COVERAGE_PARTIAL && reason_code != REASON_PARTIAL_COVERAGE && reason_code != REASON_RULE_VERSION_MISMATCH && reason_code != REASON_SUPPRESSION_EXPIRED)
                        || (coverage_code == COVERAGE_FRESH && reason_code != REASON_NONE && reason_code != REASON_RULE_VERSION_MISMATCH && reason_code != REASON_SUPPRESSION_EXPIRED)
                        || (basis_code == BASIS_ABSENT && coverage_code != COVERAGE_NO_COVERAGE)
                        || (basis_code == BASIS_INCREMENTAL && coverage_code != COVERAGE_PARTIAL)
                        || (basis_code == BASIS_KNOWN_ZERO && coverage_code != COVERAGE_FRESH)
                    )
                    && !(coverage_code == COVERAGE_UNREADABLE && confidence >= MAX_CONFIDENCE_PERMILLE)),
        },
    )
)]
pub fn envelope_gate(
    coverage_code: u8,
    reason_code: u8,
    basis_code: u8,
    confidence: u16,
) -> EnvelopeGateDecision {
    if confidence > MAX_CONFIDENCE_PERMILLE {
        return EnvelopeGateDecision::ConfidenceOutOfRange { value: confidence };
    }
    if envelope_is_inconsistent(coverage_code, reason_code, basis_code) {
        return EnvelopeGateDecision::EnvelopeInconsistent { basis_code };
    }
    if envelope_confidence_out_of_range(coverage_code, confidence) {
        return EnvelopeGateDecision::ConfidenceOutOfRange { value: confidence };
    }
    EnvelopeGateDecision::Accept
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExistingKeyFacts {
    pub existing_code: u8,
    pub incoming_code: u8,
    pub existing_amount: u64,
    pub incoming_amount: u64,
    pub existing_absent: bool,
    pub incoming_absent: bool,
    pub existing_confidence: u16,
    pub incoming_confidence: u16,
    pub existing_rank: u8,
    pub incoming_rank: u8,
}

#[cfg_attr(
    flux,
    flux::sig(fn(facts: &ExistingKeyFacts) -> bool)
)]
#[cfg_attr(inventory_verus, verus_spec(conflict => ensures
    conflict == (
        ((facts.existing_code == BASIS_GROSS || facts.existing_code == BASIS_INCREMENTAL || facts.existing_code == BASIS_UNCERTAIN)
            && (facts.incoming_code == BASIS_GROSS || facts.incoming_code == BASIS_INCREMENTAL || facts.incoming_code == BASIS_UNCERTAIN)
            && facts.existing_code != facts.incoming_code)
        || (facts.existing_code == facts.incoming_code && facts.existing_amount != facts.incoming_amount)
        || ((facts.existing_code == BASIS_KNOWN_ZERO && (facts.incoming_code == BASIS_GROSS || facts.incoming_code == BASIS_INCREMENTAL || facts.incoming_code == BASIS_UNCERTAIN))
            || (facts.incoming_code == BASIS_KNOWN_ZERO && (facts.existing_code == BASIS_GROSS || facts.existing_code == BASIS_INCREMENTAL || facts.existing_code == BASIS_UNCERTAIN)))
    ),
))]
pub fn existing_key_conflicts(facts: &ExistingKeyFacts) -> bool {
    let basis_conflict = (facts.existing_code == BASIS_GROSS
        || facts.existing_code == BASIS_INCREMENTAL
        || facts.existing_code == BASIS_UNCERTAIN)
        && (facts.incoming_code == BASIS_GROSS
            || facts.incoming_code == BASIS_INCREMENTAL
            || facts.incoming_code == BASIS_UNCERTAIN)
        && facts.existing_code != facts.incoming_code;
    let amount_conflict = facts.existing_code == facts.incoming_code
        && facts.existing_amount != facts.incoming_amount;
    let known_zero_conflict = (facts.existing_code == BASIS_KNOWN_ZERO
        && (facts.incoming_code == BASIS_GROSS
            || facts.incoming_code == BASIS_INCREMENTAL
            || facts.incoming_code == BASIS_UNCERTAIN))
        || (facts.incoming_code == BASIS_KNOWN_ZERO
            && (facts.existing_code == BASIS_GROSS
                || facts.existing_code == BASIS_INCREMENTAL
                || facts.existing_code == BASIS_UNCERTAIN));
    basis_conflict || amount_conflict || known_zero_conflict
}

#[cfg_attr(
    flux,
    flux::sig(fn(facts: &ExistingKeyFacts) -> bool)
)]
#[cfg_attr(inventory_verus, verus_spec(adverse => ensures
    adverse == (
        facts.incoming_rank > facts.existing_rank
        || (facts.existing_rank == facts.incoming_rank && facts.incoming_absent != facts.existing_absent && facts.incoming_absent)
        || (facts.existing_rank == facts.incoming_rank && facts.incoming_absent == facts.existing_absent && facts.incoming_confidence < facts.existing_confidence)
    ),
))]
pub fn existing_key_is_adverse(facts: &ExistingKeyFacts) -> bool {
    facts.incoming_rank > facts.existing_rank
        || (facts.existing_rank == facts.incoming_rank
            && facts.incoming_absent != facts.existing_absent
            && facts.incoming_absent)
        || (facts.existing_rank == facts.incoming_rank
            && facts.incoming_absent == facts.existing_absent
            && facts.incoming_confidence < facts.existing_confidence)
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (if is_default { 4int } else if unknown { 2int } else { 0int })
        + (if unscoped { 1int } else { 0int }),
))]
#[cfg_attr(flux, flux::sig(fn(bool, bool, bool) -> u8{v: v <= 5}))]
pub(crate) fn priority(is_default: bool, unknown: bool, unscoped: bool) -> u8 {
    match (is_default, unknown, unscoped) {
        (true, _, true) => 5,
        (true, _, false) => 4,
        (false, true, true) => 3,
        (false, true, false) => 2,
        (false, false, true) => 1,
        (false, false, false) => 0,
    }
}

#[cfg_attr(inventory_verus, verus_spec(eligible => ensures
    eligible == (context.eligibility is Eligible && context.scope is Known),
))]
pub(crate) fn can_assess_context(context: &EvidenceContext) -> bool {
    matches!(context.eligibility, Eligibility::Eligible)
        && matches!(context.scope, ResourceScope::Known(_))
}

#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) struct Attribution {
    pub prior_priority: u8,
    pub incoming_priority: u8,
    pub sorts_first: bool,
    pub unchanged_context: bool,
    pub position: Option<usize>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(updated: bool, incoming: bool, basis: int))]
pub(crate) enum Merge<C> {
    #[cfg_attr(flux, flux::variant((u8, u8, u64, u64) -> Merge<C>[false, false, BASIS_ABSENT]))]
    Conflict {
        existing_code: u8,
        incoming_code: u8,
        existing_amount: u64,
        incoming_amount: u64,
    },
    #[cfg_attr(flux, flux::variant(Merge<C>[false, false, BASIS_ABSENT]))]
    ReviewConflict,
    #[cfg_attr(flux, flux::variant(Merge<C>[false, false, BASIS_ABSENT]))]
    Duplicate,
    #[cfg_attr(flux, flux::variant((bool[@incoming], Evidence<C>[@basis]) -> Merge<C>[true, incoming, basis]))]
    Update {
        incoming: bool,
        selected: Evidence<C>,
    },
}

#[cfg_attr(flux, flux::sig(fn(
    prior: &Evidence<C>[@p], new: &Evidence<C>[@n], incoming: bool, context: C
) -> Merge<C>[true, incoming, if incoming { n } else { p }]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (Merge::Update { incoming, selected: if incoming {
        Evidence { context, ..*new }
    } else {
        Evidence { context, ..*prior }
    } }),
))]
#[inline]
fn select_evidence<C: Copy>(
    prior: &Evidence<C>,
    new: &Evidence<C>,
    incoming: bool,
    context: C,
) -> Merge<C> {
    if incoming {
        Merge::Update {
            incoming: true,
            selected: Evidence { context, ..*new },
        }
    } else {
        Merge::Update {
            incoming: false,
            selected: Evidence { context, ..*prior },
        }
    }
}

#[cfg_attr(flux, flux::sig(fn(
    prior: &Evidence<C>[@p], new: &Evidence<C>[@n], tie: Attribution, context: C
) -> Merge<C>{m: m.updated => m.basis == (if m.incoming { n } else { p })}))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    prior == new && tie.position == Some(0usize) && tie.unchanged_context ==> result is Duplicate,
    (result is Duplicate) ==> tie.unchanged_context && tie.position.is_some(),
    prior.coverage_class != CoverageClass::NoCoverage && !(prior.amount_basis is Absent)
        && new.coverage_class == CoverageClass::NoCoverage && new.amount_basis is Absent
        ==> result == (Merge::Update { incoming: true, selected: Evidence { context, ..*new } }),
    prior.coverage_class == CoverageClass::NoCoverage && prior.amount_basis is Absent
        && new.coverage_class != CoverageClass::NoCoverage && !(new.amount_basis is Absent)
        ==> (result is Duplicate) ||
            result == (Merge::Update { incoming: false, selected: Evidence { context, ..*prior } }),
    prior.amount_basis is Absent && new.amount_basis is Absent
        && prior.coverage_class is NoCoverage && new.coverage_class is NoCoverage
        && tie.position.is_none() ==> {
            let same_reason = prior.reason_code == new.reason_code;
            let prior_review = prior.reason_code is RuleVersionMismatch
                || prior.reason_code is SuppressionExpired;
            let new_review = new.reason_code is RuleVersionMismatch
                || new.reason_code is SuppressionExpired;
            result == if !same_reason && prior_review && new_review {
                Merge::ReviewConflict
            } else {
                let incoming = if !same_reason {
                    new_review
                } else {
                    new.confidence_permille < prior.confidence_permille
                        || (new.confidence_permille == prior.confidence_permille
                            && (tie.incoming_priority > tie.prior_priority
                                || (tie.incoming_priority == tie.prior_priority
                                    && (new.observed_at_ms < prior.observed_at_ms
                                        || (new.observed_at_ms == prior.observed_at_ms && tie.sorts_first)))))
                };
                Merge::Update { incoming, selected: if incoming {
                    Evidence { context, ..*new }
                } else {
                    Evidence { context, ..*prior }
                } }
            }
        },
    prior.coverage_class == new.coverage_class && prior.reason_code == new.reason_code
        && prior.confidence_permille == new.confidence_permille && prior.amount_basis == new.amount_basis
        ==> {
            let same_time = new.observed_at_ms == prior.observed_at_ms;
            let incoming = tie.incoming_priority > tie.prior_priority
                || (tie.incoming_priority == tie.prior_priority && (new.observed_at_ms < prior.observed_at_ms
                    || (same_time && tie.sorts_first)));
            let repeat = tie.position.is_some() && tie.unchanged_context
                && (!incoming || (tie.position == Some(0usize) && same_time));
            result == (if repeat {
                Merge::Duplicate
            } else {
                Merge::Update {
                    incoming,
                    selected: if incoming { Evidence { context, ..*new } }
                        else { Evidence { context, ..*prior } },
                }
            })
        },
    match result {
        Merge::Update { incoming, selected } =>
            selected == (if incoming { Evidence { context, ..*new } }
                else { Evidence { context, ..*prior } })
            && ((prior.amount_basis is Absent && new.amount_basis is Absent)
                ==> selected.amount_basis is Absent),
        _ => true,
    },
))]
pub(crate) fn merge<C: Copy>(
    prior: &Evidence<C>,
    new: &Evidence<C>,
    tie: Attribution,
    context: C,
) -> Merge<C> {
    let facts = ExistingKeyFacts {
        existing_code: amount_basis_code(prior.amount_basis),
        incoming_code: amount_basis_code(new.amount_basis),
        existing_amount: micros(prior.amount_basis),
        incoming_amount: micros(new.amount_basis),
        existing_absent: estimate_is_absent(prior.amount_basis),
        incoming_absent: estimate_is_absent(new.amount_basis),
        existing_confidence: prior.confidence_permille,
        incoming_confidence: new.confidence_permille,
        existing_rank: coverage_rank(prior.coverage_class),
        incoming_rank: coverage_rank(new.coverage_class),
    };
    if existing_key_conflicts(&facts) {
        return Merge::Conflict {
            existing_code: facts.existing_code,
            incoming_code: facts.incoming_code,
            existing_amount: facts.existing_amount,
            incoming_amount: facts.incoming_amount,
        };
    }
    let same_coverage = facts.existing_rank == facts.incoming_rank;
    let Some(replace) = resolve_review(
        same_coverage,
        prior.reason_code,
        new.reason_code,
        existing_key_is_adverse(&facts),
    ) else {
        return Merge::ReviewConflict;
    };
    let equivalent = same_coverage
        && same_reason(prior.reason_code, new.reason_code)
        && facts.existing_confidence == facts.incoming_confidence
        && facts.existing_code == facts.incoming_code
        && facts.existing_amount == facts.incoming_amount;
    let simultaneous = prior.observed_at_ms == new.observed_at_ms;
    let incoming = replace
        || (equivalent
            && (tie.incoming_priority > tie.prior_priority
                || (tie.incoming_priority == tie.prior_priority
                    && (new.observed_at_ms < prior.observed_at_ms
                        || (simultaneous && tie.sorts_first)))));
    match tie.position {
        Some(position)
            if tie.unchanged_context
                && (!incoming || (position == 0 && equivalent && simultaneous)) =>
        {
            Merge::Duplicate
        }
        _ => select_evidence(prior, new, incoming, context),
    }
}

#[cfg(inventory_verus)]
verus! {
    pub closed spec fn ordinary_fresh_model<C>(evidence: Evidence<C>) -> bool {
        evidence.coverage_class is Fresh && evidence.reason_code is None
            && !(evidence.amount_basis is Absent)
    }

    pub closed spec fn ordinary_stale_model<C>(evidence: Evidence<C>) -> bool {
        evidence.coverage_class is Stale && evidence.reason_code is StaleWindow
            && evidence.amount_basis is Gross
    }

    pub closed spec fn competing_recovery_model<C>(prior: Evidence<C>, new: Evidence<C>) -> bool {
        prior.observed_at_ms != new.observed_at_ms && prior.amount_basis == new.amount_basis
            && ((ordinary_fresh_model(prior) && (ordinary_fresh_model(new) || ordinary_stale_model(new)))
                || (ordinary_stale_model(prior) && ordinary_fresh_model(new)))
    }

    pub closed spec fn recovery_supersedes(observed: SnapshotEnvelope, at: u64) -> bool {
        observed.observed_at_model() < at
            && observed.0.reason_code != ReasonCode::RuleVersionMismatch
            && observed.0.reason_code != ReasonCode::SuppressionExpired
    }

    pub proof fn ordinary_fresh_model_witness() -> (evidence: Evidence<EvidenceContext>)
        ensures ordinary_fresh_model(evidence),
    {
        let evidence: Evidence<EvidenceContext> = Evidence {
            coverage_class: CoverageClass::Fresh,
            reason_code: ReasonCode::None,
            observed_at_ms: 20,
            confidence_permille: 1000,
            amount_basis: AmountBasis::Gross { usd_micros: 1 },
            context: EvidenceContext {
                eligibility: Eligibility::Eligible,
                scope: ResourceScope::Unknown,
            },
        };
        evidence
    }

    pub proof fn ordinary_stale_model_witness() -> (evidence: Evidence<EvidenceContext>)
        ensures ordinary_stale_model(evidence),
    {
        let evidence: Evidence<EvidenceContext> = Evidence {
            coverage_class: CoverageClass::Stale,
            reason_code: ReasonCode::StaleWindow,
            observed_at_ms: 10,
            confidence_permille: 1000,
            amount_basis: AmountBasis::Gross { usd_micros: 1 },
            context: EvidenceContext {
                eligibility: Eligibility::Eligible,
                scope: ResourceScope::Unknown,
            },
        };
        evidence
    }

    pub proof fn ordinary_stale_model_near_miss() -> (evidence: Evidence<EvidenceContext>)
        ensures !ordinary_stale_model(evidence),
    {
        let evidence: Evidence<EvidenceContext> = Evidence {
            coverage_class: CoverageClass::Stale,
            reason_code: ReasonCode::None,
            observed_at_ms: 10,
            confidence_permille: 1000,
            amount_basis: AmountBasis::Gross { usd_micros: 1 },
            context: EvidenceContext {
                eligibility: Eligibility::Eligible,
                scope: ResourceScope::Unknown,
            },
        };
        evidence
    }

    pub proof fn competing_recovery_model_witness()
        -> (pair: (Evidence<EvidenceContext>, Evidence<EvidenceContext>))
        ensures
            ordinary_stale_model(pair.0),
            ordinary_fresh_model(pair.1),
            competing_recovery_model(pair.0, pair.1),
    {
        let prior: Evidence<EvidenceContext> = Evidence {
            coverage_class: CoverageClass::Stale,
            reason_code: ReasonCode::StaleWindow,
            observed_at_ms: 10,
            confidence_permille: 1000,
            amount_basis: AmountBasis::Gross { usd_micros: 1 },
            context: EvidenceContext {
                eligibility: Eligibility::Eligible,
                scope: ResourceScope::Unknown,
            },
        };
        let new: Evidence<EvidenceContext> = Evidence {
            coverage_class: CoverageClass::Fresh,
            reason_code: ReasonCode::None,
            observed_at_ms: 20,
            confidence_permille: 1000,
            amount_basis: AmountBasis::Gross { usd_micros: 1 },
            context: EvidenceContext {
                eligibility: Eligibility::Eligible,
                scope: ResourceScope::Unknown,
            },
        };
        (prior, new)
    }

    pub proof fn recovery_supersedes_witness() -> (observed: SnapshotEnvelope)
        ensures recovery_supersedes(observed, 21),
    {
        let observed = SnapshotEnvelope(Evidence {
            coverage_class: CoverageClass::Fresh,
            reason_code: ReasonCode::None,
            observed_at_ms: 20,
            confidence_permille: 1000,
            amount_basis: AmountBasis::Gross { usd_micros: 1 },
            context: EvidenceContext {
                eligibility: Eligibility::Eligible,
                scope: ResourceScope::Unknown,
            },
        });
        observed
    }
}

#[cfg_attr(flux, flux::sig(fn(evidence: &Evidence<C>[@basis]) -> bool{v: v => basis != BASIS_ABSENT}))]
#[cfg_attr(inventory_verus, verus_spec(fresh => ensures fresh == ordinary_fresh_model(*evidence),))]
fn ordinary_fresh<C>(evidence: &Evidence<C>) -> bool {
    matches!(evidence.coverage_class, CoverageClass::Fresh)
        && matches!(evidence.reason_code, ReasonCode::None)
        && !estimate_is_absent(evidence.amount_basis)
}

#[cfg_attr(flux, flux::sig(fn(evidence: &Evidence<C>[@basis]) -> bool{v: v => basis == BASIS_GROSS}))]
#[cfg_attr(inventory_verus, verus_spec(stale => ensures stale == ordinary_stale_model(*evidence),))]
fn ordinary_stale<C>(evidence: &Evidence<C>) -> bool {
    matches!(evidence.coverage_class, CoverageClass::Stale)
        && matches!(evidence.reason_code, ReasonCode::StaleWindow)
        && matches!(evidence.amount_basis, AmountBasis::Gross { .. })
}

#[cfg_attr(flux, flux::sig(fn(
    prior: &Evidence<C>[@p], new: &Evidence<C>[@n]
) -> bool{v: v => p == n && p != BASIS_ABSENT}))]
#[cfg_attr(inventory_verus, verus_spec(competing => ensures competing == competing_recovery_model(*prior, *new),))]
fn competing_recovery<C>(prior: &Evidence<C>, new: &Evidence<C>) -> bool {
    prior.observed_at_ms != new.observed_at_ms
        && ((ordinary_fresh(prior) && (ordinary_fresh(new) || ordinary_stale(new)))
            || (ordinary_stale(prior) && ordinary_fresh(new)))
        && amount_basis_code(prior.amount_basis) == amount_basis_code(new.amount_basis)
        && micros(prior.amount_basis) == micros(new.amount_basis)
}

#[cfg_attr(inventory_verus, verus_spec(newer => ensures
    newer == (forall|i: int| 0 <= i < retained@.len() ==>
        recovery_supersedes(#[trigger] retained@[i].observation_model(), at)),
))]
fn supersedes_retained(retained: &[EvidenceProvenance], at: u64) -> bool {
    let len = retained.len();
    let mut index = 0usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant index <= len, len == retained@.len(), forall|i: int| 0 <= i < index ==>
            recovery_supersedes(#[trigger] retained@[i].observation_model(), at),
        decreases len - index,
    ))]
    while index < len {
        let Some(source) = retained.get(index) else {
            return false;
        };
        let observed = source.observation();
        #[cfg(inventory_verus)]
        proof! { assert(*observed == retained@[index as int].observation_model()); }
        if at <= observed.observed_at_ms() || requires_review(observed.0.reason_code) {
            #[cfg(inventory_verus)]
            proof! { assert(!recovery_supersedes(retained@[index as int].observation_model(), at)); }
            return false;
        }
        index = index.saturating_add(1);
    }
    true
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures {
    let prior = stored.envelope_model().0;
    let new = incoming.envelope_model().0;
    let retained = stored.provenance_model();
    let context = *context;
    let replay = tie.position.is_some() && tie.unchanged_context;
    let historical = stored.revoked_through.is_some() && ordinary_fresh_model(prior)
        && new.amount_basis is Absent && new.reason_code is FieldAbsent
        && new.observed_at_ms < prior.observed_at_ms;
    let competing = stored.revoked_through.is_some() && !replay && competing_recovery_model(prior, new);
    let newer = new.observed_at_ms > prior.observed_at_ms;
    let refresh = competing && newer && ordinary_stale_model(prior);
    let recover = match stored.revoked_through {
        Some(through) => new.observed_at_ms > through && tie.position.is_none()
            && (refresh || (prior.coverage_class is NoCoverage && prior.amount_basis is Absent
                && prior.reason_code is FieldAbsent))
            && ordinary_fresh_model(new) && (new.amount_basis is KnownZero || new.amount_basis is Gross)
            && context.eligibility is Eligible && context.scope is Known
            && (forall|i: int| 0 <= i < retained.len() ==>
                recovery_supersedes(#[trigger] retained[i].observation_model(), new.observed_at_ms)),
        None => false,
    };
    &&& replay ==> result is Duplicate
    &&& competing ==> {
        let incoming = newer && (!refresh || recover);
        result == (Merge::Update { incoming, selected: if incoming {
            Evidence { context, ..new }
        } else { Evidence { context, ..prior } } })
    }
    &&& !replay && historical ==>
        result == (Merge::Update { incoming: false, selected: Evidence { context, ..prior } })
    &&& (recover || (!replay && !historical && !(prior.coverage_class is NoCoverage) && !(prior.amount_basis is Absent)
        && new.coverage_class is NoCoverage && new.amount_basis is Absent))
        ==> result == (Merge::Update { incoming: true, selected: Evidence { context, ..new } })
    &&& !recover && prior.coverage_class is NoCoverage && prior.amount_basis is Absent
        && !(new.coverage_class is NoCoverage) && !(new.amount_basis is Absent)
        ==> (result is Duplicate) || result == (Merge::Update {
            incoming: false, selected: Evidence { context, ..prior },
        })
    &&& match result {
        Merge::Update { incoming: use_new, selected } => {
            let provisional = if use_new { new } else { prior };
            let source = if use_new { incoming.selected_provenance_model() }
                else { stored.selected_provenance_model() };
            let observed = source.observation_model().0;
            &&& selected == (Evidence { context, ..provisional })
            &&& selected.amount_basis == provisional.amount_basis
            &&& (provisional.amount_basis is Absent ==> selected.amount_basis is Absent)
            &&& (prior.amount_basis is Absent && new.amount_basis is Absent)
                ==> selected.amount_basis is Absent
            &&& (prior.coverage_class is NoCoverage && prior.amount_basis is Absent && !recover
                && (new.coverage_class is NoCoverage ==> new.amount_basis is Absent))
                ==> selected.amount_basis is Absent
            &&& provisional == (Evidence { context: provisional.context, ..observed })
                ==> selected == (Evidence { context, ..observed })
        },
        _ => true,
    }
},))]
#[inline]
pub(crate) fn merge_finding_evidence(
    stored: &Finding,
    incoming: &Finding,
    tie: Attribution,
    context: &EvidenceContext,
) -> Merge<EvidenceContext> {
    let prior = &stored.envelope().0;
    let new = &incoming.envelope().0;
    if tie.position.is_some() && tie.unchanged_context {
        return Merge::Duplicate;
    }
    if let Some(through) = stored.revoked_through {
        let competing = competing_recovery(prior, new);
        let newer = new.observed_at_ms > prior.observed_at_ms;
        let refresh = competing && newer && ordinary_stale(prior);
        if competing && !refresh {
            return select_evidence(prior, new, newer, *context);
        }
        let absent = matches!(prior.coverage_class, CoverageClass::NoCoverage)
            && estimate_is_absent(prior.amount_basis)
            && matches!(prior.reason_code, ReasonCode::FieldAbsent);
        if (refresh || absent)
            && new.observed_at_ms > through
            && tie.position.is_none()
            && ordinary_fresh(new)
            && matches!(
                new.amount_basis,
                AmountBasis::KnownZero | AmountBasis::Gross { .. }
            )
            && can_assess_context(context)
            && supersedes_retained(stored.provenance(), new.observed_at_ms)
        {
            return select_evidence(prior, new, true, *context);
        }
        if refresh
            || (new.observed_at_ms < prior.observed_at_ms
                && ordinary_fresh(prior)
                && estimate_is_absent(new.amount_basis)
                && matches!(new.reason_code, ReasonCode::FieldAbsent))
        {
            return select_evidence(prior, new, false, *context);
        }
    }
    merge(prior, new, tie, *context)
}

#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) enum CutoffDecision<'a> {
    Proceed,
    Duplicate(&'a Finding),
    Reject,
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == match stored.revoked_through {
        None => CutoffDecision::Proceed,
        Some(through) => {
            let candidate = incoming.selected_provenance_model();
            let next = candidate.observation_model();
            let retained = stored.provenance_model();
            let current = stored.envelope_model();
            if next.observed_at_model() > through {
                CutoffDecision::Proceed
            } else if !(next.amount_basis_model() is Absent) {
                CutoffDecision::Reject
            } else if (exists|i: int| 0 <= i < retained.len() && #[trigger] retained[i] == candidate) {
                CutoffDecision::Duplicate(stored)
            } else if next.observed_at_model() == through && current.observed_at_model() == through
                && current.amount_basis_model() is Absent {
                CutoffDecision::Proceed
            } else {
                CutoffDecision::Reject
            }
        },
    },
))]
pub(crate) fn cutoff_decision<'a>(stored: &'a Finding, incoming: &Finding) -> CutoffDecision<'a> {
    let Some(through) = stored.revoked_through else {
        return CutoffDecision::Proceed;
    };
    let candidate = incoming.selected_provenance();
    let next = candidate.observation();
    let observed_at = next.observed_at_ms();
    if observed_at > through {
        return CutoffDecision::Proceed;
    }
    if !estimate_is_absent(next.amount_basis()) {
        return CutoffDecision::Reject;
    }
    if retains_exact(stored.provenance(), candidate) {
        return CutoffDecision::Duplicate(stored);
    }
    let current = stored.envelope();
    if observed_at == through
        && current.observed_at_ms() == through
        && estimate_is_absent(current.amount_basis())
    {
        return CutoffDecision::Proceed;
    }
    CutoffDecision::Reject
}
