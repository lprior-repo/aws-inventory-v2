//! wrds02 — RDS idle reader and unused proxy hygiene checks.
//!
//! Pure, deterministic, table-driven; no I/O. Each check ID is isolated: a
//! deployed database resource only ever matches the check whose eligible kind
//! it actually is, and only its own evidence and priced component are emitted.
//! Reader-instance pricing is joined only on a resolved monthly run-rate for
//! the exact resource. Proxy charges are request-based and remain explicitly
//! unpriced without proven request counts and authoritative quote support. Missing required evidence yields [`Classification::NotAssessed`],
//! never a zero, a negative, or a savings claim. An active resource is a
//! counterexample that does not match.

#[cfg(inventory_verus)]
use vstd::prelude::*;

/// Stable check IDs — one per policy slice. Never renumbered.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    /// A reader (replica) endpoint whose observed connection count over the
    /// lookback window is at or below the idle ceiling.
    IdleReader,
    /// An RDS Proxy whose observed connection count over the lookback window
    /// is at or below the idle ceiling.
    UnusedProxy,
}

impl CheckId {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result@ == match self {
            CheckId::IdleReader => "wrds02.idle_reader"@,
            CheckId::UnusedProxy => "wrds02.unused_proxy"@,
        },
    ))]
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::IdleReader => "wrds02.idle_reader",
            CheckId::UnusedProxy => "wrds02.unused_proxy",
        }
    }

    pub const fn finding_rule_id(&self) -> &'static [u8] {
        match self {
            CheckId::IdleReader => b"wrds02.idle_reader",
            CheckId::UnusedProxy => b"wrds02.unused_proxy",
        }
    }
}

/// Deployed kinds this slice distinguishes.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceKind {
    /// A reader instance (`AWS::RDS::DBInstance` serving a reader role).
    ReaderInstance,
    /// An RDS Proxy (`AWS::RDS::Proxy`).
    Proxy,
    /// Any other observed kind; never eligible for either check.
    Other,
}

/// Protection or retention state observed on the resource. Some protection
/// blocks cleanup guidance entirely: the check yields an explicit not-assessed
/// reason, never a savings claim and never "active" misclassification.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Protection {
    DeletionProtection,
    BackupRetention,
}

/// Per-resource evidence. Absence means unknown, never zero.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RdsEvidence {
    pub kind: ResourceKind,
    /// Observed connections to the resource during the lookback window.
    pub connections_in_window: Option<i128>,
    /// Observation interval in hours; a measured interval must be positive.
    /// `None` is unknown and `Some(0)` is invalid, never evidence of idleness.
    pub lookback_hours: Option<i128>,
    /// Observed protection or retention state, if any.
    pub protection: Option<Protection>,
    /// Digest binding the evidence to the exact deployed resource.
    pub deployed_resource_digest: Option<[u8; 32]>,
    /// Hash of the observed database engine and instance type used to bind a
    /// reader's Price List product to this deployed resource.
    pub price_identity_digest: Option<[u8; 32]>,
    /// Hash of the observed RDS Proxy class used to bind a proxy's hourly offer.
    pub proxy_class_digest: Option<[u8; 32]>,
}

/// Proven monthly run-rate in USD micros, resolved from the price index for
/// the exact resource. `None` means the rate was not resolved — the affected
/// ID is then not-assessed rather than priced at a guess.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct MonthlyRate {
    pub usd_micros_per_month: Option<i128>,
}

#[cfg_attr(inventory_verus, verus_verify)]
impl MonthlyRate {
    /// Construct an unbound rate for pure classification only.
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == unbound_rate_spec(usd_micros_per_month),
    ))]
    pub(crate) const fn unbound(usd_micros_per_month: Option<i128>) -> Self {
        Self {
            usd_micros_per_month,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    /// Connections were not observed in the window.
    MissingConnections,
    /// The observation interval was not observed.
    MissingLookbackHours,
    /// Connections are negative or a measured interval is not positive.
    InvalidQuantity,
    /// The monthly run-rate was not resolved for this exact resource.
    MissingMonthlyRate,
    /// The exact RDS Price List request did not resolve a quote.
    PriceQuoteUnavailable,
    /// The quote request was bound to a different deployed resource.
    PriceResourceMismatch,
    /// The resolved run-rate is negative.
    InvalidRate,
    /// Protection or retention blocks cleanup guidance for this resource.
    RetentionProtected,
    /// Evidence is not bound to a deployed resource identity.
    MissingDeployedIdentity,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Classification {
    Priced { monthly_savings: i128 },
    BelowThreshold { delta: i128 },
    NotAssessed(NotAssessedReason),
    NotEligible,
}

#[cfg(inventory_verus)]
verus! {


pub open spec fn unbound_rate_spec(usd_micros_per_month: Option<i128>) -> MonthlyRate {
    MonthlyRate { usd_micros_per_month }
}

pub open spec fn opt_nonneg_spec(value: Option<i128>) -> bool {
    match value {
        Some(v) => v >= 0,
        None => true,
    }
}

/// Connections must be non-negative and a measured interval positive; absent
/// evidence remains unknown rather than becoming zero.
pub open spec fn quantities_valid_spec(e: RdsEvidence) -> bool {
    opt_nonneg_spec(e.connections_in_window)
        && match e.lookback_hours {
            Some(hours) => hours > 0,
            None => true,
        }
}

pub open spec fn resolved_rate_spec(rate: MonthlyRate) -> Option<i128> {
    match rate.usd_micros_per_month {
        Some(r) if r >= 0 => Some(r),
        _ => None,
    }
}

/// The single threshold decision: a strictly positive savings at or above the
/// threshold flags; anything else (below threshold, zero or negative) does not.
pub open spec fn threshold_classification_spec(delta: i128, threshold: i128) -> Classification {
    if delta > 0 && delta >= threshold {
        Classification::Priced { monthly_savings: delta }
    } else {
        Classification::BelowThreshold { delta }
    }
}

/// The either-side invariant holds for every savings/threshold pair.
pub open spec fn either_side_spec(delta: i128, threshold: i128) -> bool {
    match threshold_classification_spec(delta, threshold) {
        Classification::Priced { monthly_savings } =>
            monthly_savings == delta && delta > 0 && delta >= threshold,
        Classification::BelowThreshold { delta: d } =>
            d == delta && (delta <= 0 || delta < threshold),
        _ => false,
    }
}

/// Eligibility isolates the check IDs: a resource only ever matches the check
/// whose kind it actually is.
pub open spec fn eligible_kind_spec(check: CheckId, kind: ResourceKind) -> bool {
    match check {
        CheckId::IdleReader => kind == ResourceKind::ReaderInstance,
        CheckId::UnusedProxy => kind == ResourceKind::Proxy,
    }
}

/// The resource is idle when its observed connections are at or below the
/// ceiling. `false` when connections are unknown — unknown is not idle.
pub open spec fn idle_spec(e: RdsEvidence, ceiling: i128) -> bool {
    match e.connections_in_window {
        Some(connections) => connections <= ceiling,
        None => false,
    }
}

/// One (check, resource) classification, mirroring exec `classify` ordering
/// exactly: eligibility gate, deployed identity, quantities, active
/// counterexample, protection, then the priced join and threshold.
pub open spec fn classify_spec(
    check: CheckId,
    e: RdsEvidence,
    rate: MonthlyRate,
    idle_connection_ceiling: i128,
    savings_threshold: i128,
) -> Classification {
    if !eligible_kind_spec(check, e.kind) {
        Classification::NotEligible
    } else if e.deployed_resource_digest.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
    } else if !quantities_valid_spec(e) {
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    } else if e.connections_in_window.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingConnections)
    } else if e.lookback_hours.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingLookbackHours)
    } else if !idle_spec(e, idle_connection_ceiling) {
        // Active counterexample: no match, no savings.
        Classification::BelowThreshold { delta: 0 }
    } else if e.protection.is_some() {
        Classification::NotAssessed(NotAssessedReason::RetentionProtected)
    } else if check == CheckId::UnusedProxy {
        // Proxy request counts have no authoritative price component here.
        Classification::NotAssessed(NotAssessedReason::PriceQuoteUnavailable)
    } else {
        match rate.usd_micros_per_month {
            None => Classification::NotAssessed(NotAssessedReason::MissingMonthlyRate),
            Some(r) if r < 0 => Classification::NotAssessed(NotAssessedReason::InvalidRate),
            Some(savings) => threshold_classification_spec(savings, savings_threshold),
        }
    }
}

} // verus!

fn quantities_are_invalid(e: RdsEvidence) -> bool {
    matches!(e.connections_in_window, Some(connections) if connections < 0)
        || matches!(e.lookback_hours, Some(hours) if hours <= 0)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == threshold_classification_spec(delta, threshold),
))]
pub(crate) fn threshold_classification(delta: i128, threshold: i128) -> Classification {
    if delta > 0 && delta >= threshold {
        Classification::Priced {
            monthly_savings: delta,
        }
    } else {
        Classification::BelowThreshold { delta }
    }
}

/// Classify one deployed resource against one check. Returns `NotEligible`
/// when the kind does not match the check, `NotAssessed` when required
/// evidence, identity or pricing is unavailable, `BelowThreshold { delta: 0 }`
/// for an active resource (no match, no savings), otherwise the threshold
/// comparison decides `Priced` vs `BelowThreshold`.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(check, e, rate, idle_connection_ceiling, savings_threshold),
))]
pub(crate) fn classify(
    check: CheckId,
    e: RdsEvidence,
    rate: MonthlyRate,
    idle_connection_ceiling: i128,
    savings_threshold: i128,
) -> Classification {
    let eligible = match check {
        CheckId::IdleReader => e.kind == ResourceKind::ReaderInstance,
        CheckId::UnusedProxy => e.kind == ResourceKind::Proxy,
    };
    if !eligible {
        return Classification::NotEligible;
    }
    let Some(_) = e.deployed_resource_digest else {
        return Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity);
    };
    if quantities_are_invalid(e) {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    let Some(connections) = e.connections_in_window else {
        return Classification::NotAssessed(NotAssessedReason::MissingConnections);
    };
    if e.lookback_hours.is_none() {
        return Classification::NotAssessed(NotAssessedReason::MissingLookbackHours);
    }
    if connections > idle_connection_ceiling {
        // Active counterexample: no match, no savings, nothing published.
        return Classification::BelowThreshold { delta: 0 };
    }
    if e.protection.is_some() {
        return Classification::NotAssessed(NotAssessedReason::RetentionProtected);
    }
    if check == CheckId::UnusedProxy {
        return Classification::NotAssessed(NotAssessedReason::PriceQuoteUnavailable);
    }
    match rate.usd_micros_per_month {
        None => Classification::NotAssessed(NotAssessedReason::MissingMonthlyRate),
        Some(r) if r < 0 => Classification::NotAssessed(NotAssessedReason::InvalidRate),
        Some(savings) => threshold_classification(savings, savings_threshold),
    }
}
