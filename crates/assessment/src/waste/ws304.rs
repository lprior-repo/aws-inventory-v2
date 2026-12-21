//! ws304 — S3 storage waste checks: cold IA objects and archive retrieval
//! break-even.
//!
//! Pure, deterministic, table-driven; no I/O. No authoritative S3 offer quote
//! (source, date, region, currency, billing unit and scope) is available here,
//! so legacy scalar rates are not pricing evidence. Missing required evidence
//! yields [`Classification::NotAssessed`], never zero or a savings claim.
//!
//! Each check ID is isolated by its actual storage class. Retention locks
//! suppress cleanup guidance and never create pricing evidence.

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    ColdIaObjects = 0,
    ArchiveRetrievalBreakeven = 1,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (check == CheckId::ColdIaObjects ==> result == 0u8)
    && (check == CheckId::ArchiveRetrievalBreakeven ==> result == 1u8),
))]
pub const fn ws304_check_code(check: CheckId) -> u8 {
    match check {
        CheckId::ColdIaObjects => 0,
        CheckId::ArchiveRetrievalBreakeven => 1,
    }
}

/// Shared input to the executable classifier core. Thresholds are legacy gate
/// values in USD hundredths/month. Stored size is whole GiB and access age/lookback are
/// whole days. No rate is accepted until it is bound to an authoritative quote.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Ws304CoreInput {
    /// 0 = cold IA; 1 = archive retrieval break-even.
    #[cfg(inventory_verus)]
    pub(super) check: u8,
    #[cfg(not(inventory_verus))]
    check: u8,
    /// 0 = S3 object; other codes are excluded resource kinds.
    #[cfg(inventory_verus)]
    pub(super) resource_kind: u8,
    #[cfg(not(inventory_verus))]
    resource_kind: u8,
    /// 0 = Standard, 1 = Standard-IA, 2 = OneZone-IA,
    /// 3 = Glacier Flexible Retrieval, 4 = Deep Archive.
    #[cfg(inventory_verus)]
    pub(super) storage_class: u8,
    #[cfg(not(inventory_verus))]
    storage_class: u8,
    #[cfg(inventory_verus)]
    pub(super) scope_complete: bool,
    #[cfg(not(inventory_verus))]
    scope_complete: bool,
    /// Proven stored size in whole GiB.
    #[cfg(inventory_verus)]
    pub(super) stored_gib: Option<i128>,
    #[cfg(not(inventory_verus))]
    stored_gib: Option<i128>,
    /// Proven whole days since last access.
    #[cfg(inventory_verus)]
    pub(super) access_days: Option<i128>,
    #[cfg(not(inventory_verus))]
    access_days: Option<i128>,
    /// Observed retrieval cost in legacy USD hundredths/month; `None` means unknown.
    #[cfg(inventory_verus)]
    pub(super) retrieval_cost_hundredths_month: Option<i128>,
    #[cfg(not(inventory_verus))]
    retrieval_cost_hundredths_month: Option<i128>,
    /// Legacy policy gate in USD hundredths/month; not a storage-price quote.
    #[cfg(inventory_verus)]
    pub(super) threshold_hundredths_month: i128,
    #[cfg(not(inventory_verus))]
    threshold_hundredths_month: i128,
    #[cfg(inventory_verus)]
    pub(super) lookback_days: i128,
    #[cfg(not(inventory_verus))]
    lookback_days: i128,
}

/// Core outcome codes: decision 0=NotEligible or 1=NotAssessed; reasons
/// 1..9 follow `NotAssessedReason`. Without an authoritative quote, this core
/// emits only NotEligible or NotAssessed.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Ws304CoreOutput {
    #[cfg(inventory_verus)]
    pub(super) decision: u8,
    #[cfg(not(inventory_verus))]
    decision: u8,
    #[cfg(inventory_verus)]
    pub(super) reason: u8,
    #[cfg(not(inventory_verus))]
    reason: u8,
    #[cfg(inventory_verus)]
    pub(super) component_hundredths_month: i128,
    #[cfg(not(inventory_verus))]
    component_hundredths_month: i128,
    #[cfg(inventory_verus)]
    pub(super) remediation: u8,
    #[cfg(not(inventory_verus))]
    remediation: u8,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.decision == decision && result.reason == reason
        && result.component_hundredths_month == component_hundredths_month
        && result.remediation == remediation,
))]
fn ws304_core_output(
    decision: u8,
    reason: u8,
    component_hundredths_month: i128,
    remediation: u8,
) -> Ws304CoreOutput {
    Ws304CoreOutput {
        decision,
        reason,
        component_hundredths_month,
        remediation,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.decision == 0 || result.decision == 1,
    result.component_hundredths_month == 0,
))]
pub(super) fn classify_ws304_core(input: Ws304CoreInput) -> Ws304CoreOutput {
    if input.resource_kind != 0 {
        return ws304_core_output(0, 0, 0, 0);
    }
    if !input.scope_complete {
        return ws304_core_output(1, 8, 0, 0);
    }
    if input.check > 1 {
        return ws304_core_output(1, 3, 0, 0);
    }
    let check_is_ia = input.check == 0;
    let eligible = if check_is_ia {
        input.storage_class == 1 || input.storage_class == 2
    } else {
        input.storage_class == 3 || input.storage_class == 4
    };
    if !eligible {
        return ws304_core_output(0, 0, 0, 0);
    }
    let days = match input.access_days {
        Some(value) => value,
        None => return ws304_core_output(1, 6, 0, 0),
    };
    if days < 0 {
        return ws304_core_output(1, 1, 0, 0);
    }
    if input.lookback_days <= 0 {
        return ws304_core_output(1, 3, 0, 0);
    }
    if days < input.lookback_days {
        return ws304_core_output(0, 0, 0, 0);
    }
    let gib = match input.stored_gib {
        Some(value) => value,
        None => return ws304_core_output(1, 4, 0, 0),
    };
    if gib < 0 {
        return ws304_core_output(1, 1, 0, 0);
    }
    if check_is_ia {
        if input.threshold_hundredths_month < 0 {
            return ws304_core_output(1, 3, 0, 0);
        }
    } else {
        let retrieval = match input.retrieval_cost_hundredths_month {
            Some(value) => value,
            None => return ws304_core_output(1, 7, 0, 0),
        };
        if retrieval < 0 {
            return ws304_core_output(1, 1, 0, 0);
        }
        if input.threshold_hundredths_month < 0 {
            return ws304_core_output(1, 3, 0, 0);
        }
    }
    // No authoritative, scoped offer quote is available to this classifier.
    // Keep the valid evidence, but do not compute hypothetical savings or
    // allow them across the publication API.
    ws304_core_output(1, 5, 0, 0)
}

// =====================================================================
// Verus-native data types for proof fixtures; classification calls the same
// executable `classify_ws304_core` as the Cargo implementation.
// =====================================================================
#[cfg(inventory_verus)]
verus! {


#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceKind {
    Object,
    Bucket,
    MultipartUpload,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StorageClass {
    Standard,
    StandardIa,
    OneZoneIa,
    GlacierFlexibleRetrieval,
    DeepArchive,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObjectEvidence {
    pub subject_id: i128,
    pub resource_kind: ResourceKind,
    pub storage_class: StorageClass,
    pub scope_complete: bool,
    pub stored_gib: Option<i128>,
    pub last_accessed_days_ago: Option<i128>,
    /// Proven retrieval cost in USD hundredths/month; `None` is unknown.
    pub retrieval_cost_month: Option<i128>,
    pub retention_locked: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ws304Policy {
    /// Minimum cold-IA component in USD hundredths/month (10 = $0.10).
    pub cold_ia_threshold: i128,
    /// Minimum archive delta in USD hundredths/month (1 = $0.01).
    pub archive_break_even_threshold: i128,
    pub cold_ia_lookback_days: i128,
    pub archive_lookback_days: i128,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ws304Rates {
    /// USD hundredths/GiB-month (100 represents USD 1.00/GiB-month).
    pub ia_per_gib_month: Option<i128>,
    /// USD hundredths/GiB-month (100 represents USD 1.00/GiB-month).
    pub archive_per_gib_month: Option<i128>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remediation {
    DeleteObject,
    RestoreAndDelete,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    InvalidQuantity,
    InvalidRate,
    InvalidPolicy,
    MissingQuantity,
    MissingRate,
    MissingObservation,
    MissingRetrievalCost,
    MissingDependencyScope,
    ArithmeticOverflow,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Classification {
    Priced { monthly_savings: i128, remediation: Option<Remediation> },
    BelowThreshold { monthly_cost: i128 },
    NotAssessed(NotAssessedReason),
    NotEligible,
}

/// Legacy scalar-rate fixture used to prove the consumer ignores unbound quotes.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.ia_per_gib_month == Some(1i128),
    result.archive_per_gib_month == Some(1i128),
))]
pub fn rates_all() -> Ws304Rates {
    Ws304Rates { ia_per_gib_month: Some(1), archive_per_gib_month: Some(1) }
}

/// Concrete policy defaults used by the proof harness.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.cold_ia_threshold == 10,
    result.archive_break_even_threshold == 1,
    result.cold_ia_lookback_days == 30,
    result.archive_lookback_days == 90,
))]
pub fn policy_default() -> Ws304Policy {
    Ws304Policy {
        cold_ia_threshold: 10,
        archive_break_even_threshold: 1,
        cold_ia_lookback_days: 30,
        archive_lookback_days: 90,
    }
}


/// The production boundary intentionally omits unbound legacy scalar rates.
/// This adapter is shared by the Cargo consumer and the Verus proof harness so
/// CheckId-to-core routing and the no-authoritative-quote decision cannot drift.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.check == ws304_check_code(check)
    && result.threshold_hundredths_month == if check == CheckId::ColdIaObjects {
        policy.cold_ia_threshold
    } else { policy.archive_break_even_threshold }
    && result.lookback_days == if check == CheckId::ColdIaObjects {
        policy.cold_ia_lookback_days
    } else { policy.archive_lookback_days }
    && result.resource_kind == match ev.resource_kind {
        ResourceKind::Object => 0u8,
        ResourceKind::Bucket => 1u8,
        ResourceKind::MultipartUpload => 2u8,
    }
    && result.storage_class == match ev.storage_class {
        StorageClass::Standard => 0u8,
        StorageClass::StandardIa => 1u8,
        StorageClass::OneZoneIa => 2u8,
        StorageClass::GlacierFlexibleRetrieval => 3u8,
        StorageClass::DeepArchive => 4u8,
    }
    && result.scope_complete == ev.scope_complete
    && result.stored_gib == ev.stored_gib
    && result.access_days == ev.last_accessed_days_ago
    && result.retrieval_cost_hundredths_month == ev.retrieval_cost_month,
))]
pub(super) fn ws304_consumer_core_input(
    check: CheckId,
    ev: ObjectEvidence,
    policy: Ws304Policy,
) -> Ws304CoreInput {
    let (threshold, lookback) = match check {
        CheckId::ColdIaObjects => (policy.cold_ia_threshold, policy.cold_ia_lookback_days),
        CheckId::ArchiveRetrievalBreakeven => (
            policy.archive_break_even_threshold,
            policy.archive_lookback_days,
        ),
    };
    let storage_class = match ev.storage_class {
        StorageClass::Standard => 0u8,
        StorageClass::StandardIa => 1u8,
        StorageClass::OneZoneIa => 2u8,
        StorageClass::GlacierFlexibleRetrieval => 3u8,
        StorageClass::DeepArchive => 4u8,
    };
    let resource_kind = match ev.resource_kind {
        ResourceKind::Object => 0u8,
        ResourceKind::Bucket => 1u8,
        ResourceKind::MultipartUpload => 2u8,
    };
    Ws304CoreInput {
        check: ws304_check_code(check),
        resource_kind,
        storage_class,
        scope_complete: ev.scope_complete,
        stored_gib: ev.stored_gib,
        access_days: ev.last_accessed_days_ago,
        retrieval_cost_hundredths_month: ev.retrieval_cost_month,
        threshold_hundredths_month: threshold,
        lookback_days: lookback,
    }
}

/// Maps each production-core decision code to its public finding disposition.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (core.decision == 0 ==> result == Classification::NotEligible)
    && (core.decision == 1 && core.reason == 1 ==> result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity))
    && (core.decision == 1 && core.reason == 2 ==> result == Classification::NotAssessed(NotAssessedReason::InvalidRate))
    && (core.decision == 1 && core.reason == 3 ==> result == Classification::NotAssessed(NotAssessedReason::InvalidPolicy))
    && (core.decision == 1 && core.reason == 4 ==> result == Classification::NotAssessed(NotAssessedReason::MissingQuantity))
    && (core.decision == 1 && core.reason == 5 ==> result == Classification::NotAssessed(NotAssessedReason::MissingRate))
    && (core.decision == 1 && core.reason == 6 ==> result == Classification::NotAssessed(NotAssessedReason::MissingObservation))
    && (core.decision == 1 && core.reason == 7 ==> result == Classification::NotAssessed(NotAssessedReason::MissingRetrievalCost))
    && (core.decision == 1 && core.reason == 8 ==> result == Classification::NotAssessed(NotAssessedReason::MissingDependencyScope))
    && (core.decision == 1 && (core.reason < 1 || core.reason > 8)
        ==> result == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow))
    && (core.decision == 2 ==> result == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow))
    && (core.decision == 3 ==> result == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow))
    && (core.decision > 3 ==> result == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)),
))]
pub(super) fn ws304_classification_from_core(core: Ws304CoreOutput) -> Classification {
    match core.decision {
        0 => Classification::NotEligible,
        1 => Classification::NotAssessed(match core.reason {
            1 => NotAssessedReason::InvalidQuantity,
            2 => NotAssessedReason::InvalidRate,
            3 => NotAssessedReason::InvalidPolicy,
            4 => NotAssessedReason::MissingQuantity,
            5 => NotAssessedReason::MissingRate,
            6 => NotAssessedReason::MissingObservation,
            7 => NotAssessedReason::MissingRetrievalCost,
            8 => NotAssessedReason::MissingDependencyScope,
            _ => NotAssessedReason::ArithmeticOverflow,
        }),
        2 | 3 => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
        _ => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
    }
}

/// Executable Verus adapter for the same production core used by Cargo.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (ev.resource_kind != ResourceKind::Object ==> result == Classification::NotEligible)
    && (ev.resource_kind == ResourceKind::Object && !ev.scope_complete
        ==> result == Classification::NotAssessed(NotAssessedReason::MissingDependencyScope))
    && (check == CheckId::ColdIaObjects && ev.resource_kind == ResourceKind::Object
        && ev.scope_complete && ev.storage_class == StorageClass::Standard
        ==> result == Classification::NotEligible)
    && (check == CheckId::ColdIaObjects && ev.resource_kind == ResourceKind::Object
        && ev.scope_complete && ev.storage_class == StorageClass::DeepArchive
        ==> result == Classification::NotEligible)
    && (check == CheckId::ArchiveRetrievalBreakeven && ev.resource_kind == ResourceKind::Object
        && ev.scope_complete && (ev.storage_class == StorageClass::StandardIa
            || ev.storage_class == StorageClass::OneZoneIa)
        ==> result == Classification::NotEligible)
    && (check == CheckId::ColdIaObjects && ev.resource_kind == ResourceKind::Object
        && ev.scope_complete && (ev.storage_class == StorageClass::StandardIa
            || ev.storage_class == StorageClass::OneZoneIa)
        && ev.last_accessed_days_ago.is_none()
        ==> result == Classification::NotAssessed(NotAssessedReason::MissingObservation))
    && (check == CheckId::ArchiveRetrievalBreakeven && ev.resource_kind == ResourceKind::Object
        && ev.scope_complete && (ev.storage_class == StorageClass::GlacierFlexibleRetrieval
            || ev.storage_class == StorageClass::DeepArchive)
        && ev.last_accessed_days_ago.is_none()
        ==> result == Classification::NotAssessed(NotAssessedReason::MissingObservation))
    && (check == CheckId::ArchiveRetrievalBreakeven && ev.resource_kind == ResourceKind::Object
        && ev.scope_complete && (ev.storage_class == StorageClass::GlacierFlexibleRetrieval
            || ev.storage_class == StorageClass::DeepArchive)
        && ev.last_accessed_days_ago.is_some()
        && ev.last_accessed_days_ago.unwrap() >= policy.archive_lookback_days
        && ev.stored_gib.is_some() && ev.stored_gib.unwrap() >= 0
        && policy.archive_lookback_days > 0
        && ev.retrieval_cost_month.is_none()
        ==> result == Classification::NotAssessed(NotAssessedReason::MissingRetrievalCost))
    && (check == CheckId::ColdIaObjects && ev.resource_kind == ResourceKind::Object
        && ev.scope_complete && (ev.storage_class == StorageClass::StandardIa
            || ev.storage_class == StorageClass::OneZoneIa)
        && ev.last_accessed_days_ago.is_some()
        && ev.last_accessed_days_ago.unwrap() >= policy.cold_ia_lookback_days
        && ev.stored_gib.is_some() && ev.stored_gib.unwrap() >= 0
        && policy.cold_ia_lookback_days > 0
        && policy.cold_ia_threshold >= 0
        ==> result == Classification::NotAssessed(NotAssessedReason::MissingRate))
    && (check == CheckId::ArchiveRetrievalBreakeven && ev.resource_kind == ResourceKind::Object
        && ev.scope_complete && (ev.storage_class == StorageClass::GlacierFlexibleRetrieval
            || ev.storage_class == StorageClass::DeepArchive)
        && ev.last_accessed_days_ago.is_some()
        && ev.last_accessed_days_ago.unwrap() >= policy.archive_lookback_days
        && ev.stored_gib.is_some() && ev.stored_gib.unwrap() >= 0
        && ev.retrieval_cost_month.is_some() && ev.retrieval_cost_month.unwrap() >= 0
        && policy.archive_lookback_days > 0 && policy.archive_break_even_threshold >= 0
        ==> result == Classification::NotAssessed(NotAssessedReason::MissingRate))
    && (check == CheckId::ColdIaObjects && ev.resource_kind == ResourceKind::Object
        && ev.scope_complete && (ev.storage_class == StorageClass::StandardIa
            || ev.storage_class == StorageClass::OneZoneIa)
        && ev.last_accessed_days_ago == Some(60i128) && ev.stored_gib == Some(100i128)
        && ev.retrieval_cost_month.is_none()
        && policy.cold_ia_lookback_days == 30 && policy.cold_ia_threshold == 10
        && !ev.retention_locked
        ==> result == Classification::NotAssessed(NotAssessedReason::MissingRate))
    && (check == CheckId::ColdIaObjects && ev.resource_kind == ResourceKind::Object
        && ev.scope_complete && ev.storage_class == StorageClass::StandardIa
        && ev.last_accessed_days_ago == Some(60i128) && ev.stored_gib == Some(10i128)
        && ev.retrieval_cost_month.is_none()
        && policy.cold_ia_lookback_days == 30 && policy.cold_ia_threshold == 10
        && !ev.retention_locked
        ==> result == Classification::NotAssessed(NotAssessedReason::MissingRate))
    && (check == CheckId::ColdIaObjects && ev.resource_kind == ResourceKind::Object
        && ev.scope_complete && ev.storage_class == StorageClass::StandardIa
        && ev.last_accessed_days_ago == Some(60i128) && ev.stored_gib == Some(9i128)
        && ev.retrieval_cost_month.is_none()
        && policy.cold_ia_lookback_days == 30 && policy.cold_ia_threshold == 10
        ==> result == Classification::NotAssessed(NotAssessedReason::MissingRate))
    && (check == CheckId::ColdIaObjects && ev.resource_kind == ResourceKind::Object
        && ev.scope_complete && ev.storage_class == StorageClass::StandardIa
        && ev.last_accessed_days_ago == Some(60i128) && ev.stored_gib == Some(100i128)
        && policy.cold_ia_lookback_days == 30 && policy.cold_ia_threshold == 10
        && ev.retrieval_cost_month.is_none()
        && ev.retention_locked
        ==> result == Classification::NotAssessed(NotAssessedReason::MissingRate))
    && (check == CheckId::ColdIaObjects && ev.resource_kind == ResourceKind::Object
        && ev.scope_complete && ev.storage_class == StorageClass::StandardIa
        && ev.last_accessed_days_ago == Some(60i128) && ev.stored_gib == Some(-5i128)
        && policy.cold_ia_lookback_days == 30 && policy.cold_ia_threshold == 10
        ==> result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity))
    && (check == CheckId::ArchiveRetrievalBreakeven && ev.resource_kind == ResourceKind::Object
        && ev.scope_complete && ev.storage_class == StorageClass::DeepArchive
        && ev.last_accessed_days_ago == Some(120i128) && ev.stored_gib == Some(500i128)
        && ev.retrieval_cost_month == Some(120i128) && policy.archive_lookback_days == 90
        && policy.archive_break_even_threshold == 1
        && !ev.retention_locked
        ==> result == Classification::NotAssessed(NotAssessedReason::MissingRate))
    && (check == CheckId::ArchiveRetrievalBreakeven && ev.resource_kind == ResourceKind::Object
        && ev.scope_complete && ev.storage_class == StorageClass::DeepArchive
        && ev.last_accessed_days_ago == Some(120i128) && ev.stored_gib == Some(100i128)
        && ev.retrieval_cost_month == Some(500i128) && policy.archive_lookback_days == 90
        && policy.archive_break_even_threshold == 1
        ==> result == Classification::NotAssessed(NotAssessedReason::MissingRate))
))]
pub fn classify(
    check: CheckId,
    ev: ObjectEvidence,
    policy: Ws304Policy,
    _rates: Ws304Rates,
) -> Classification {
    let core_input = ws304_consumer_core_input(check, ev, policy);
    let core_result = classify_ws304_core(core_input);
    ws304_classification_from_core(core_result)
}



} // verus!

// =====================================================================
// Cargo-native API and consumer types. Classification decisions remain in the
// shared `classify_ws304_core` above; this block only adapts domain enums.
// =====================================================================

/// Stable check IDs — one per S3 storage waste signal.
#[cfg(not(inventory_verus))]
impl CheckId {
    /// Stable registration key; never renumbered.
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::ColdIaObjects => "ws304.cold_ia_objects",
            CheckId::ArchiveRetrievalBreakeven => "ws304.archive_retrieval_breakeven",
        }
    }
}

/// Resource kinds this slice distinguishes; only S3 objects carry the eligible
/// storage-class and evidence signals.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceKind {
    Object,
    Bucket,
    MultipartUpload,
}

/// S3 storage classes this slice distinguishes.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StorageClass {
    Standard,
    StandardIa,
    OneZoneIa,
    GlacierFlexibleRetrieval,
    DeepArchive,
}

/// Inventory evidence. Absent amounts and observations are unknown, never zero.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObjectEvidence {
    /// Deterministic subject identity; one item per (subject, check) at most.
    pub subject_id: i128,
    pub resource_kind: ResourceKind,
    pub storage_class: StorageClass,
    /// True only when both the inventory and access-observation dependency
    /// scopes for this object were complete.
    pub scope_complete: bool,
    /// Proven stored size in whole GiB, scaled 1:1; `None` when unknown.
    pub stored_gib: Option<i128>,
    /// Whole days since last proven access; `None` means the observation
    /// interval is unavailable, never zero.
    pub last_accessed_days_ago: Option<i128>,
    /// Proven retrieval cost in USD hundredths/month; `None` is unknown.
    pub retrieval_cost_month: Option<i128>,
    /// Retention/protection lock; blocks cleanup guidance but not pricing.
    pub retention_locked: bool,
}

/// Policy knobs: legacy threshold gates are USD hundredths/month; lookbacks are days.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ws304Policy {
    /// Legacy cold IA gate in USD hundredths/month (10 = USD 0.10/month).
    pub cold_ia_threshold: i128,
    /// Legacy archive gate in USD hundredths/month (1 = USD 0.01/month).
    pub archive_break_even_threshold: i128,
    /// Cold-access lookback, in days.
    pub cold_ia_lookback_days: i128,
    /// Archive-access lookback, in days.
    pub archive_lookback_days: i128,
}

#[cfg(not(inventory_verus))]
impl Ws304Policy {
    /// Conservative starting policy: legacy threshold gates are USD hundredths/month
    /// (10 IA = $0.10; 1 archive = $0.01) with 30-day IA and 90-day lookbacks.
    pub const fn default_policy() -> Self {
        Self {
            cold_ia_threshold: 10,
            archive_break_even_threshold: 1,
            cold_ia_lookback_days: 30,
            archive_lookback_days: 90,
        }
    }
}

/// Legacy caller-supplied scalar values that lack authoritative catalog-offer
/// identity, source/effective date, region, currency, billing unit and scope.
/// They remain API-compatible but cannot support a savings claim.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ws304Rates {
    /// USD hundredths/GiB-month (100 represents USD 1.00/GiB-month).
    pub ia_per_gib_month: Option<i128>,
    /// USD hundredths/GiB-month (100 represents USD 1.00/GiB-month).
    pub archive_per_gib_month: Option<i128>,
}

#[cfg(not(inventory_verus))]
impl Ws304Rates {
    /// Legacy compatibility fixture. Supplying these values does not authorize
    /// production pricing; no authoritative catalog quote is represented.
    pub const fn resolved(ia_per_gib_month: i128, archive_per_gib_month: i128) -> Self {
        Self {
            ia_per_gib_month: Some(ia_per_gib_month),
            archive_per_gib_month: Some(archive_per_gib_month),
        }
    }
}

/// Legacy outcome variant retained for schema compatibility; this classifier
/// never emits a price without an authoritative, scoped quote.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remediation {
    DeleteObject,
    RestoreAndDelete,
}

/// Why a check could not be assessed; always maps to "no savings claim".
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    /// A proven quantity, observation interval or retrieval cost is negative.
    InvalidQuantity,
    /// A supplied pricing scalar is malformed.
    InvalidRate,
    /// The configured threshold or lookback window is invalid.
    InvalidPolicy,
    /// The proven stored size for this object was not supplied.
    MissingQuantity,
    /// No authoritative, scoped storage-rate offer quote was available.
    MissingRate,
    /// The last-access observation interval is unavailable.
    MissingObservation,
    /// The archive retrieval cost was not supplied.
    MissingRetrievalCost,
    /// The inventory/access dependency scope is incomplete.
    MissingDependencyScope,
    /// A required multiply or subtract would overflow i128.
    ArithmeticOverflow,
}

/// The outcome for one (check, object) pair.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    /// Priced monthly component; guidance is suppressed when retention-locked.
    Priced {
        monthly_savings: i128,
        remediation: Option<Remediation>,
    },
    /// Component computed but non-positive or strictly below the threshold.
    BelowThreshold { monthly_cost: i128 },
    /// Evidence insufficient — no savings claim is made.
    NotAssessed(NotAssessedReason),
    /// Resource kind, dependency scope or storage class excludes this check.
    NotEligible,
}

/// One row of the policy table: eligible kind/classes, AWS source and units,
/// evidenced signal, threshold in USD hundredths/month, lookback, exclusions
/// and remediation. Evidence amount persistence is converted to USD micros.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolicyRow {
    pub id: CheckId,
    pub eligible_kind: &'static str,
    pub eligible_classes: &'static [StorageClass],
    pub aws_source: &'static str,
    pub units: &'static str,
    pub evidenced_signal: &'static str,
    /// USD hundredths/month; for example, 10 is USD 0.10/month.
    pub threshold: i128,
    pub lookback_days: i128,
    pub exclusions: &'static str,
    pub remediation: Remediation,
}

#[cfg(not(inventory_verus))]
const IA_CLASSES: [StorageClass; 2] = [StorageClass::StandardIa, StorageClass::OneZoneIa];

#[cfg(not(inventory_verus))]
const ARCHIVE_CLASSES: [StorageClass; 2] = [
    StorageClass::GlacierFlexibleRetrieval,
    StorageClass::DeepArchive,
];

#[cfg(not(inventory_verus))]
const COLD_IA_ROW: PolicyRow = PolicyRow {
    id: CheckId::ColdIaObjects,
    eligible_kind: "s3-object",
    eligible_classes: &IA_CLASSES,
    aws_source: "aws:s3:ListObjectsV2 + S3 access observations",
    units: "stored GiB; prospective currency USD; rate hundredths/GiB-month and candidate/threshold hundredths/month; age/lookback in days; no AWS offer-source/date/region/currency/unit/scope-bound rate exists, so no amount is priced",
    evidenced_signal: "IA-class object not accessed for at least the cold lookback; this is a hygiene candidate, not estimated cost or savings, and remains unpriced without an authoritative offer quote",
    threshold: 10,
    lookback_days: 30,
    exclusions: "non-object kinds; non-IA storage classes; unavailable or incomplete inventory/access evidence is not assessed; object age/minimum-duration charges and retrieval fees are not modeled, so do not infer realized savings; retention lock suppresses guidance",
    remediation: Remediation::DeleteObject,
};

#[cfg(not(inventory_verus))]
const ARCHIVE_ROW: PolicyRow = PolicyRow {
    id: CheckId::ArchiveRetrievalBreakeven,
    eligible_kind: "s3-object",
    eligible_classes: &ARCHIVE_CLASSES,
    aws_source: "aws:s3:ListObjectsV2 + S3 access observations",
    units: "stored GiB; prospective currency USD; rate hundredths/GiB-month and retrieval/delta/threshold hundredths/month; age/lookback in days; no AWS offer-source/date/region/currency/unit/scope-bound rate exists, so no amount is priced",
    evidenced_signal: "archive-class object cold beyond lookback with retrieval evidence; no storage-cost delta or savings claim without an authoritative offer quote",
    threshold: 1,
    lookback_days: 90,
    exclusions: "non-object kinds; non-archive storage classes; unavailable or incomplete inventory/access evidence is not assessed; retrieval requests/bytes are not inferred from cost alone; retention lock suppresses guidance",
    remediation: Remediation::RestoreAndDelete,
};

/// The policy table; one row per stable ID.
#[cfg(not(inventory_verus))]
pub const POLICY_TABLE: [PolicyRow; 2] = [COLD_IA_ROW, ARCHIVE_ROW];

#[cfg(not(inventory_verus))]
pub const MAX_WS304_OBJECTS: usize = 512;

#[cfg(not(inventory_verus))]
pub const fn row_for(check: CheckId) -> PolicyRow {
    match check {
        CheckId::ColdIaObjects => COLD_IA_ROW,
        CheckId::ArchiveRetrievalBreakeven => ARCHIVE_ROW,
    }
}

#[cfg(not(inventory_verus))]
pub mod consumer;

#[cfg(not(inventory_verus))]
pub use consumer::{
    EvaluationError, PricingEvidenceStatus, PricingUnavailableReason, SavingsLine,
    SavingsPublication, Ws304Item, Ws304ReportProjection, classify, evaluate_ws304,
    project_ws304_report, project_ws304_savings, publish_ws304_savings, record_ws304_findings,
};

#[cfg(all(test, not(inventory_verus)))]
mod tests;
