#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]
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
    flux::sig(fn(digest_eq: bool, period_a: u64, period_b: u64) -> bool[digest_eq && period_a == period_b])
)]
#[cfg_attr(
    inventory_verus,
    verus_spec(observation_key_eq => ensures
        observation_key_eq <==> (digest_eq && period_a == period_b),
    )
)]
pub fn observation_key_eq(digest_eq: bool, period_a: u64, period_b: u64) -> bool {
    digest_eq && period_a == period_b
}

#[cfg_attr(inventory_verus, verus_verify)]
pub struct Identity<'a> {
    pub rule: &'a [u8],
    pub version: &'a [u8],
    pub subject: &'a [u8],
    pub period: u64,
}

#[cfg_attr(inventory_verus, verus_spec(matched => ensures
    matched == (a.period == b.period && a.rule@ == b.rule@
        && a.version@ == b.version@ && a.subject@ == b.subject@),
))]
pub fn finding_matches(a: Identity<'_>, b: Identity<'_>) -> bool {
    a.period == b.period
        && same_field(a.rule, b.rule)
        && same_field(a.version, b.version)
        && same_field(a.subject, b.subject)
}

#[cfg_attr(inventory_verus, verus_spec(equal => ensures equal == (left@ == right@),))]
fn same_field(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut index = 0usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            left.len() == right.len(),
            index <= left.len(),
            forall|i: int| 0 <= i < index ==> left@[i] == right@[i],
        decreases left.len() - index,
    ))]
    while index < left.len() {
        if left.get(index) != right.get(index) {
            return false;
        }
        index = index.saturating_add(1);
    }
    #[cfg(inventory_verus)]
    proof! { assert(left@ =~= right@); }
    true
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Evidence<C> {
    pub(crate) coverage_class: CoverageClass,
    pub(crate) reason_code: ReasonCode,
    pub(crate) observed_at_ms: u64,
    pub(crate) confidence_permille: u16,
    pub(crate) amount_basis: AmountBasis,
    pub(crate) context: C,
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.1 == (replace || (equivalent && new.observed_at_ms < prior.observed_at_ms)),
    result.0 == (if result.1 { new } else { prior }),
    (replace && new.amount_basis is Absent) ==> result.0.amount_basis is Absent,
    (!replace && !equivalent && prior.amount_basis is Absent) ==> result.0.amount_basis is Absent,
))]
pub(crate) fn select<C>(
    prior: Evidence<C>,
    new: Evidence<C>,
    replace: bool,
    equivalent: bool,
) -> (Evidence<C>, bool) {
    let incoming = replace || (equivalent && new.observed_at_ms < prior.observed_at_ms);
    if incoming {
        (new, true)
    } else {
        (prior, false)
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

#[cfg_attr(inventory_verus, verus_spec(absent => ensures absent == (basis is Absent),))]
pub fn estimate_is_absent(basis: AmountBasis) -> bool {
    basis_code_is_absent(amount_basis_code(basis))
}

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

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExistingKeyDecision {
    Duplicate,
    ReplaceAdverse,
    Conflict {
        existing_code: u8,
        incoming_code: u8,
        existing_amount: u64,
        incoming_amount: u64,
    },
}

#[cfg_attr(
    flux,
    flux::sig(fn(facts: ExistingKeyFacts) -> bool)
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
pub fn existing_key_conflicts(facts: ExistingKeyFacts) -> bool {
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
    flux::sig(fn(facts: ExistingKeyFacts) -> bool)
)]
#[cfg_attr(inventory_verus, verus_spec(adverse => ensures
    adverse == (
        facts.incoming_rank > facts.existing_rank
        || (facts.existing_rank == facts.incoming_rank && facts.incoming_absent != facts.existing_absent && facts.incoming_absent)
        || (facts.existing_rank == facts.incoming_rank && facts.incoming_absent == facts.existing_absent && facts.incoming_confidence < facts.existing_confidence)
    ),
))]
pub fn existing_key_is_adverse(facts: ExistingKeyFacts) -> bool {
    facts.incoming_rank > facts.existing_rank
        || (facts.existing_rank == facts.incoming_rank
            && facts.incoming_absent != facts.existing_absent
            && facts.incoming_absent)
        || (facts.existing_rank == facts.incoming_rank
            && facts.incoming_absent == facts.existing_absent
            && facts.incoming_confidence < facts.existing_confidence)
}
#[cfg_attr(
    inventory_verus,
    verus_spec(existing_key_decision =>
        ensures match existing_key_decision {
            ExistingKeyDecision::Conflict { existing_code: ec, incoming_code: ic, existing_amount: ea, incoming_amount: ia } =>
                ((facts.existing_code == BASIS_GROSS || facts.existing_code == BASIS_INCREMENTAL || facts.existing_code == BASIS_UNCERTAIN)
                    && (facts.incoming_code == BASIS_GROSS || facts.incoming_code == BASIS_INCREMENTAL || facts.incoming_code == BASIS_UNCERTAIN)
                    && facts.existing_code != facts.incoming_code
                    || (facts.existing_code == facts.incoming_code && facts.existing_amount != facts.incoming_amount)
                    || ((facts.existing_code == BASIS_KNOWN_ZERO && (facts.incoming_code == BASIS_GROSS || facts.incoming_code == BASIS_INCREMENTAL || facts.incoming_code == BASIS_UNCERTAIN))
                        || (facts.incoming_code == BASIS_KNOWN_ZERO && (facts.existing_code == BASIS_GROSS || facts.existing_code == BASIS_INCREMENTAL || facts.existing_code == BASIS_UNCERTAIN))))
                    && ec == facts.existing_code && ic == facts.incoming_code && ea == facts.existing_amount && ia == facts.incoming_amount,
            ExistingKeyDecision::ReplaceAdverse =>
                !((facts.existing_code == BASIS_GROSS || facts.existing_code == BASIS_INCREMENTAL || facts.existing_code == BASIS_UNCERTAIN)
                    && (facts.incoming_code == BASIS_GROSS || facts.incoming_code == BASIS_INCREMENTAL || facts.incoming_code == BASIS_UNCERTAIN)
                    && facts.existing_code != facts.incoming_code
                    || (facts.existing_code == facts.incoming_code && facts.existing_amount != facts.incoming_amount)
                    || ((facts.existing_code == BASIS_KNOWN_ZERO && (facts.incoming_code == BASIS_GROSS || facts.incoming_code == BASIS_INCREMENTAL || facts.incoming_code == BASIS_UNCERTAIN))
                        || (facts.incoming_code == BASIS_KNOWN_ZERO && (facts.existing_code == BASIS_GROSS || facts.existing_code == BASIS_INCREMENTAL || facts.existing_code == BASIS_UNCERTAIN))))
                && (facts.incoming_rank > facts.existing_rank
                    || (facts.existing_rank == facts.incoming_rank && facts.incoming_absent != facts.existing_absent && facts.incoming_absent)
                    || (facts.existing_rank == facts.incoming_rank && facts.incoming_absent == facts.existing_absent && facts.incoming_confidence < facts.existing_confidence)),
            ExistingKeyDecision::Duplicate =>
                !((facts.existing_code == BASIS_GROSS || facts.existing_code == BASIS_INCREMENTAL || facts.existing_code == BASIS_UNCERTAIN)
                    && (facts.incoming_code == BASIS_GROSS || facts.incoming_code == BASIS_INCREMENTAL || facts.incoming_code == BASIS_UNCERTAIN)
                    && facts.existing_code != facts.incoming_code
                    || (facts.existing_code == facts.incoming_code && facts.existing_amount != facts.incoming_amount)
                    || ((facts.existing_code == BASIS_KNOWN_ZERO && (facts.incoming_code == BASIS_GROSS || facts.incoming_code == BASIS_INCREMENTAL || facts.incoming_code == BASIS_UNCERTAIN))
                        || (facts.incoming_code == BASIS_KNOWN_ZERO && (facts.existing_code == BASIS_GROSS || facts.existing_code == BASIS_INCREMENTAL || facts.existing_code == BASIS_UNCERTAIN))))
                && !(facts.incoming_rank > facts.existing_rank
                    || (facts.existing_rank == facts.incoming_rank && facts.incoming_absent != facts.existing_absent && facts.incoming_absent)
                    || (facts.existing_rank == facts.incoming_rank && facts.incoming_absent == facts.existing_absent && facts.incoming_confidence < facts.existing_confidence)),
        },
    )
)]
pub fn existing_key_decision(facts: ExistingKeyFacts) -> ExistingKeyDecision {
    let conflict = existing_key_conflicts(facts);
    let adverse = existing_key_is_adverse(facts);
    if conflict {
        return ExistingKeyDecision::Conflict {
            existing_code: facts.existing_code,
            incoming_code: facts.incoming_code,
            existing_amount: facts.existing_amount,
            incoming_amount: facts.incoming_amount,
        };
    }
    if adverse {
        return ExistingKeyDecision::ReplaceAdverse;
    }
    ExistingKeyDecision::Duplicate
}

#[cfg(inventory_verus)]
verus! {
    fn repeat_observation_bridge(
        basis: AmountBasis, amount: u64, rank: u8, confidence: u16, reason: ReasonCode,
    ) {
        let code = amount_basis_code(basis);
        let absent = estimate_is_absent(basis);
        let zero = estimate_is_known_zero(basis);
        assert(!(absent && zero));
        let decision = existing_key_decision(ExistingKeyFacts {
            existing_code: code, incoming_code: code,
            existing_amount: amount, incoming_amount: amount,
            existing_absent: absent, incoming_absent: absent,
            existing_confidence: confidence, incoming_confidence: confidence,
            existing_rank: rank, incoming_rank: rank,
        });
        assert(decision is Duplicate);
        let replacement = resolve_review(true, reason, reason, false);
        assert(replacement == Some(false));
    }

    fn missing_evidence_bridge(confidence: u16, amount: u64, basis: AmountBasis, rank: u8)
        requires rank < 4, !(basis is Absent),
    {
        let absent = AmountBasis::Absent;
        let missing_code = amount_basis_code(absent);
        let other_code = amount_basis_code(basis);
        let missing = estimate_is_absent(absent);
        let known_zero = estimate_is_known_zero(absent);
        assert(missing && !known_zero);
        let degrade = existing_key_decision(ExistingKeyFacts {
            existing_code: other_code, incoming_code: missing_code,
            existing_amount: amount, incoming_amount: 0,
            existing_absent: false, incoming_absent: missing,
            existing_confidence: confidence, incoming_confidence: 0,
            existing_rank: rank, incoming_rank: 4,
        });
        assert(degrade is ReplaceAdverse);
        let restore = existing_key_decision(ExistingKeyFacts {
            existing_code: missing_code, incoming_code: other_code,
            existing_amount: 0, incoming_amount: amount,
            existing_absent: missing, incoming_absent: false,
            existing_confidence: 0, incoming_confidence: confidence,
            existing_rank: 4, incoming_rank: rank,
        });
        assert(restore is Duplicate);
    }
}
