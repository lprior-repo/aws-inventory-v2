#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "ws304/flux_core.rs"]
mod flux_core;

#[repr(u8)]
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    ColdIaObjects = 0,
    ArchiveRetrievalBreakeven = 1,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(ws304_check_code_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == ws304_check_code_spec(check),
))]
pub const fn ws304_check_code(check: CheckId) -> u8 {
    match check {
        CheckId::ColdIaObjects => 0,
        CheckId::ArchiveRetrievalBreakeven => 1,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Ws304CoreInput {
    #[cfg(inventory_verus)]
    pub(super) check: u8,
    #[cfg(not(inventory_verus))]
    check: u8,
    #[cfg(inventory_verus)]
    pub(super) resource_kind: u8,
    #[cfg(not(inventory_verus))]
    resource_kind: u8,
    #[cfg(inventory_verus)]
    pub(super) storage_class: u8,
    #[cfg(not(inventory_verus))]
    storage_class: u8,
    #[cfg(inventory_verus)]
    pub(super) scope_complete: bool,
    #[cfg(not(inventory_verus))]
    scope_complete: bool,
    #[cfg(inventory_verus)]
    pub(super) stored_gib: Option<i128>,
    #[cfg(not(inventory_verus))]
    stored_gib: Option<i128>,
    #[cfg(inventory_verus)]
    pub(super) access_days: Option<i128>,
    #[cfg(not(inventory_verus))]
    access_days: Option<i128>,
    #[cfg(inventory_verus)]
    pub(super) retrieval_cost_hundredths_month: Option<i128>,
    #[cfg(not(inventory_verus))]
    retrieval_cost_hundredths_month: Option<i128>,
    #[cfg(inventory_verus)]
    pub(super) threshold_hundredths_month: i128,
    #[cfg(not(inventory_verus))]
    threshold_hundredths_month: i128,
    #[cfg(inventory_verus)]
    pub(super) lookback_days: i128,
    #[cfg(not(inventory_verus))]
    lookback_days: i128,
}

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
    input.resource_kind != 0 ==> result.decision == 0,
    input.resource_kind == 0 && !input.scope_complete
        ==> result.decision == 1 && result.reason == 8,
    input.resource_kind == 0 && input.scope_complete && input.check > 1
        ==> result.decision == 1 && result.reason == 3,
    input.resource_kind == 0 && input.scope_complete && input.check == 0
        && input.storage_class != 1 && input.storage_class != 2
        ==> result.decision == 0,
    input.resource_kind == 0 && input.scope_complete && input.check == 1
        && input.storage_class != 3 && input.storage_class != 4
        ==> result.decision == 0,
    input.resource_kind == 0 && input.scope_complete
        && ((input.check == 0 && (input.storage_class == 1 || input.storage_class == 2))
            || (input.check == 1 && (input.storage_class == 3 || input.storage_class == 4)))
        && input.access_days.is_none()
        ==> result.decision == 1 && result.reason == 6,
    input.resource_kind == 0 && input.scope_complete
        && ((input.check == 0 && (input.storage_class == 1 || input.storage_class == 2))
            || (input.check == 1 && (input.storage_class == 3 || input.storage_class == 4)))
        && input.access_days.is_some() && input.access_days->Some_0 < 0
        ==> result.decision == 1 && result.reason == 1,
    input.resource_kind == 0 && input.scope_complete
        && ((input.check == 0 && (input.storage_class == 1 || input.storage_class == 2))
            || (input.check == 1 && (input.storage_class == 3 || input.storage_class == 4)))
        && input.access_days.is_some() && input.access_days->Some_0 >= 0
        && input.lookback_days <= 0
        ==> result.decision == 1 && result.reason == 3,
    input.resource_kind == 0 && input.scope_complete
        && ((input.check == 0 && (input.storage_class == 1 || input.storage_class == 2))
            || (input.check == 1 && (input.storage_class == 3 || input.storage_class == 4)))
        && input.access_days.is_some() && input.access_days->Some_0 >= 0
        && input.lookback_days > 0 && input.access_days->Some_0 < input.lookback_days
        ==> result.decision == 0,
    input.resource_kind == 0 && input.scope_complete && input.check == 0
        && (input.storage_class == 1 || input.storage_class == 2)
        && input.access_days.is_some() && input.access_days->Some_0 >= input.lookback_days
        && input.lookback_days > 0 && input.stored_gib.is_none()
        ==> result.decision == 1 && result.reason == 4,
    input.resource_kind == 0 && input.scope_complete && input.check == 0
        && (input.storage_class == 1 || input.storage_class == 2)
        && input.access_days.is_some() && input.access_days->Some_0 >= input.lookback_days
        && input.lookback_days > 0 && input.stored_gib.is_some()
        && input.stored_gib->Some_0 < 0
        ==> result.decision == 1 && result.reason == 1,
    input.resource_kind == 0 && input.scope_complete && input.check == 0
        && (input.storage_class == 1 || input.storage_class == 2)
        && input.access_days.is_some() && input.access_days->Some_0 >= input.lookback_days
        && input.lookback_days > 0 && input.stored_gib.is_some()
        && input.stored_gib->Some_0 >= 0 && input.threshold_hundredths_month < 0
        ==> result.decision == 1 && result.reason == 3,
    input.resource_kind == 0 && input.scope_complete && input.check == 0
        && (input.storage_class == 1 || input.storage_class == 2)
        && input.access_days.is_some() && input.access_days->Some_0 >= input.lookback_days
        && input.lookback_days > 0 && input.stored_gib.is_some()
        && input.stored_gib->Some_0 >= 0 && input.threshold_hundredths_month >= 0
        ==> result.decision == 1 && result.reason == 5,
    input.resource_kind == 0 && input.scope_complete && input.check == 1
        && (input.storage_class == 3 || input.storage_class == 4)
        && input.access_days.is_some() && input.access_days->Some_0 >= input.lookback_days
        && input.lookback_days > 0 && input.stored_gib.is_none()
        ==> result.decision == 1 && result.reason == 4,
    input.resource_kind == 0 && input.scope_complete && input.check == 1
        && (input.storage_class == 3 || input.storage_class == 4)
        && input.access_days.is_some() && input.access_days->Some_0 >= input.lookback_days
        && input.lookback_days > 0 && input.stored_gib.is_some()
        && input.stored_gib->Some_0 < 0
        ==> result.decision == 1 && result.reason == 1,
    input.resource_kind == 0 && input.scope_complete && input.check == 1
        && (input.storage_class == 3 || input.storage_class == 4)
        && input.access_days.is_some() && input.access_days->Some_0 >= input.lookback_days
        && input.lookback_days > 0 && input.stored_gib.is_some()
        && input.stored_gib->Some_0 >= 0 && input.retrieval_cost_hundredths_month.is_none()
        ==> result.decision == 1 && result.reason == 7,
    input.resource_kind == 0 && input.scope_complete && input.check == 1
        && (input.storage_class == 3 || input.storage_class == 4)
        && input.access_days.is_some() && input.access_days->Some_0 >= input.lookback_days
        && input.lookback_days > 0 && input.stored_gib.is_some()
        && input.stored_gib->Some_0 >= 0
        && input.retrieval_cost_hundredths_month.is_some()
        && input.retrieval_cost_hundredths_month->Some_0 < 0
        ==> result.decision == 1 && result.reason == 1,
    input.resource_kind == 0 && input.scope_complete && input.check == 1
        && (input.storage_class == 3 || input.storage_class == 4)
        && input.access_days.is_some() && input.access_days->Some_0 >= input.lookback_days
        && input.lookback_days > 0 && input.stored_gib.is_some()
        && input.stored_gib->Some_0 >= 0
        && input.retrieval_cost_hundredths_month.is_some()
        && input.retrieval_cost_hundredths_month->Some_0 >= 0
        && input.threshold_hundredths_month < 0
        ==> result.decision == 1 && result.reason == 3,
    input.resource_kind == 0 && input.scope_complete && input.check == 1
        && (input.storage_class == 3 || input.storage_class == 4)
        && input.access_days.is_some() && input.access_days->Some_0 >= input.lookback_days
        && input.lookback_days > 0 && input.stored_gib.is_some()
        && input.stored_gib->Some_0 >= 0
        && input.retrieval_cost_hundredths_month.is_some()
        && input.retrieval_cost_hundredths_month->Some_0 >= 0
        && input.threshold_hundredths_month >= 0
        ==> result.decision == 1 && result.reason == 5,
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
    if check_is_ia {
        let (quantity_present, gib) = match input.stored_gib {
            Some(value) => (true, value),
            None => (false, 0),
        };
        let reason =
            flux_core::cold_ia_reason(quantity_present, gib, input.threshold_hundredths_month);
        return ws304_core_output(1, reason, 0, 0);
    }
    let (quantity_present, gib) = match input.stored_gib {
        Some(value) => (true, value),
        None => (false, 0),
    };
    let (retrieval_present, retrieval) = match input.retrieval_cost_hundredths_month {
        Some(value) => (true, value),
        None => (false, 0),
    };
    let reason = flux_core::archive_reason(
        quantity_present,
        gib,
        retrieval_present,
        retrieval,
        input.threshold_hundredths_month,
    );
    ws304_core_output(1, reason, 0, 0)
}

#[cfg(inventory_verus)]
verus! {

pub open spec fn ws304_check_code_spec(check: CheckId) -> u8 {
    match check {
        CheckId::ColdIaObjects => 0u8,
        CheckId::ArchiveRetrievalBreakeven => 1u8,
    }
}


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
    pub retrieval_cost_month: Option<i128>,
    pub retention_locked: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ws304Policy {
    pub cold_ia_threshold: i128,
    pub archive_break_even_threshold: i128,
    pub cold_ia_lookback_days: i128,
    pub archive_lookback_days: i128,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ws304Rates {
    pub ia_per_gib_month: Option<i128>,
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

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.ia_per_gib_month == Some(1i128),
    result.archive_per_gib_month == Some(1i128),
))]
pub fn rates_all() -> Ws304Rates {
    Ws304Rates { ia_per_gib_month: Some(1), archive_per_gib_month: Some(1) }
}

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


#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.check == ws304_check_code_spec(check)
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

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    ((ev.resource_kind != ResourceKind::Object ==> result == Classification::NotEligible)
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
        && ev.last_accessed_days_ago->Some_0 < 0
        ==> result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity))
    && (check == CheckId::ArchiveRetrievalBreakeven && ev.resource_kind == ResourceKind::Object
        && ev.scope_complete && (ev.storage_class == StorageClass::GlacierFlexibleRetrieval
            || ev.storage_class == StorageClass::DeepArchive)
        && ev.last_accessed_days_ago.is_some()
        && ev.last_accessed_days_ago->Some_0 >= 0
        && policy.archive_lookback_days > 0
        && ev.last_accessed_days_ago->Some_0 < policy.archive_lookback_days
        ==> result == Classification::NotEligible)
    && (check == CheckId::ArchiveRetrievalBreakeven && ev.resource_kind == ResourceKind::Object
        && ev.scope_complete && (ev.storage_class == StorageClass::GlacierFlexibleRetrieval
            || ev.storage_class == StorageClass::DeepArchive)
        && ev.last_accessed_days_ago.is_some()
        && ev.last_accessed_days_ago->Some_0 >= policy.archive_lookback_days
        && policy.archive_lookback_days > 0 && ev.stored_gib.is_none()
        ==> result == Classification::NotAssessed(NotAssessedReason::MissingQuantity))
    && (check == CheckId::ArchiveRetrievalBreakeven && ev.resource_kind == ResourceKind::Object
        && ev.scope_complete && (ev.storage_class == StorageClass::GlacierFlexibleRetrieval
            || ev.storage_class == StorageClass::DeepArchive)
        && ev.last_accessed_days_ago.is_some()
        && ev.last_accessed_days_ago->Some_0 >= policy.archive_lookback_days
        && policy.archive_lookback_days > 0 && ev.stored_gib.is_some()
        && ev.stored_gib->Some_0 < 0
        ==> result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity))
    && (check == CheckId::ArchiveRetrievalBreakeven && ev.resource_kind == ResourceKind::Object
        && ev.scope_complete && (ev.storage_class == StorageClass::GlacierFlexibleRetrieval
            || ev.storage_class == StorageClass::DeepArchive)
        && ev.last_accessed_days_ago.is_some()
        && ev.last_accessed_days_ago->Some_0 >= policy.archive_lookback_days
        && ev.stored_gib.is_some() && ev.stored_gib->Some_0 >= 0
        && policy.archive_lookback_days > 0 && ev.retrieval_cost_month.is_none()
        ==> result == Classification::NotAssessed(NotAssessedReason::MissingRetrievalCost))
    && (check == CheckId::ArchiveRetrievalBreakeven && ev.resource_kind == ResourceKind::Object
        && ev.scope_complete && (ev.storage_class == StorageClass::GlacierFlexibleRetrieval
            || ev.storage_class == StorageClass::DeepArchive)
        && ev.last_accessed_days_ago.is_some()
        && ev.last_accessed_days_ago->Some_0 >= policy.archive_lookback_days
        && ev.stored_gib.is_some() && ev.stored_gib->Some_0 >= 0
        && ev.retrieval_cost_month.is_some() && ev.retrieval_cost_month->Some_0 < 0
        && policy.archive_lookback_days > 0
        ==> result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity))
    && (check == CheckId::ArchiveRetrievalBreakeven && ev.resource_kind == ResourceKind::Object
        && ev.scope_complete && (ev.storage_class == StorageClass::GlacierFlexibleRetrieval
            || ev.storage_class == StorageClass::DeepArchive)
        && ev.last_accessed_days_ago.is_some()
        && ev.last_accessed_days_ago->Some_0 >= 0
        && ev.last_accessed_days_ago->Some_0 >= policy.archive_lookback_days
        && ev.stored_gib.is_some() && ev.stored_gib->Some_0 >= 0
        && ev.retrieval_cost_month.is_some() && ev.retrieval_cost_month->Some_0 >= 0
        && policy.archive_lookback_days <= 0
        ==> result == Classification::NotAssessed(NotAssessedReason::InvalidPolicy))
    && (check == CheckId::ArchiveRetrievalBreakeven && ev.resource_kind == ResourceKind::Object
        && ev.scope_complete && (ev.storage_class == StorageClass::GlacierFlexibleRetrieval
            || ev.storage_class == StorageClass::DeepArchive)
        && ev.last_accessed_days_ago.is_some()
        && ev.last_accessed_days_ago->Some_0 >= policy.archive_lookback_days
        && ev.stored_gib.is_some() && ev.stored_gib->Some_0 >= 0
        && ev.retrieval_cost_month.is_some() && ev.retrieval_cost_month->Some_0 >= 0
        && policy.archive_lookback_days > 0 && policy.archive_break_even_threshold < 0
        ==> result == Classification::NotAssessed(NotAssessedReason::InvalidPolicy))
    && (check == CheckId::ArchiveRetrievalBreakeven && ev.resource_kind == ResourceKind::Object
        && ev.scope_complete && (ev.storage_class == StorageClass::GlacierFlexibleRetrieval
            || ev.storage_class == StorageClass::DeepArchive)
        && ev.last_accessed_days_ago.is_some()
        && ev.last_accessed_days_ago->Some_0 >= policy.archive_lookback_days
        && ev.stored_gib.is_some() && ev.stored_gib->Some_0 >= 0
        && ev.retrieval_cost_month.is_some() && ev.retrieval_cost_month->Some_0 >= 0
        && policy.archive_lookback_days > 0 && policy.archive_break_even_threshold >= 0
        ==> result == Classification::NotAssessed(NotAssessedReason::MissingRate))
    && (check == CheckId::ColdIaObjects && ev.resource_kind == ResourceKind::Object
        && ev.scope_complete && ev.storage_class == StorageClass::StandardIa
        && ev.last_accessed_days_ago == Some(60i128) && ev.stored_gib == Some(100i128)
        && policy.cold_ia_lookback_days == 30 && policy.cold_ia_threshold == 10
        && ev.retrieval_cost_month.is_none()
        && ev.retention_locked
        ==> result == Classification::NotAssessed(NotAssessedReason::MissingRate))
    && (check == CheckId::ColdIaObjects && ev.resource_kind == ResourceKind::Object
        && ev.scope_complete && (ev.storage_class == StorageClass::StandardIa
            || ev.storage_class == StorageClass::OneZoneIa)
        && ev.last_accessed_days_ago.is_some()
        && ev.last_accessed_days_ago->Some_0 < 0
        ==> result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity))
    && (check == CheckId::ColdIaObjects && ev.resource_kind == ResourceKind::Object
        && ev.scope_complete && (ev.storage_class == StorageClass::StandardIa
            || ev.storage_class == StorageClass::OneZoneIa)
        && ev.last_accessed_days_ago.is_some()
        && ev.last_accessed_days_ago->Some_0 >= 0
        && policy.cold_ia_lookback_days <= 0
        ==> result == Classification::NotAssessed(NotAssessedReason::InvalidPolicy))
    && (check == CheckId::ColdIaObjects && ev.resource_kind == ResourceKind::Object
        && ev.scope_complete && (ev.storage_class == StorageClass::StandardIa
            || ev.storage_class == StorageClass::OneZoneIa)
        && ev.last_accessed_days_ago.is_some()
        && ev.last_accessed_days_ago->Some_0 >= 0
        && policy.cold_ia_lookback_days > 0
        && ev.last_accessed_days_ago->Some_0 < policy.cold_ia_lookback_days
        ==> result == Classification::NotEligible)
    && (check == CheckId::ColdIaObjects && ev.resource_kind == ResourceKind::Object
        && ev.scope_complete && (ev.storage_class == StorageClass::StandardIa
            || ev.storage_class == StorageClass::OneZoneIa)
        && ev.last_accessed_days_ago.is_some()
        && ev.last_accessed_days_ago->Some_0 >= policy.cold_ia_lookback_days
        && policy.cold_ia_lookback_days > 0 && ev.stored_gib.is_none()
        ==> result == Classification::NotAssessed(NotAssessedReason::MissingQuantity))
    && (check == CheckId::ColdIaObjects && ev.resource_kind == ResourceKind::Object
        && ev.scope_complete && (ev.storage_class == StorageClass::StandardIa
            || ev.storage_class == StorageClass::OneZoneIa)
        && ev.last_accessed_days_ago.is_some()
        && ev.last_accessed_days_ago->Some_0 >= policy.cold_ia_lookback_days
        && policy.cold_ia_lookback_days > 0 && ev.stored_gib.is_some()
        && ev.stored_gib->Some_0 < 0
        ==> result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity))
    && (check == CheckId::ColdIaObjects && ev.resource_kind == ResourceKind::Object
        && ev.scope_complete && (ev.storage_class == StorageClass::StandardIa
            || ev.storage_class == StorageClass::OneZoneIa)
        && ev.last_accessed_days_ago.is_some()
        && ev.last_accessed_days_ago->Some_0 >= policy.cold_ia_lookback_days
        && policy.cold_ia_lookback_days > 0 && ev.stored_gib.is_some()
        && ev.stored_gib->Some_0 >= 0 && policy.cold_ia_threshold < 0
        ==> result == Classification::NotAssessed(NotAssessedReason::InvalidPolicy))
    && (check == CheckId::ColdIaObjects && ev.resource_kind == ResourceKind::Object
        && ev.scope_complete && (ev.storage_class == StorageClass::StandardIa
            || ev.storage_class == StorageClass::OneZoneIa)
        && ev.last_accessed_days_ago.is_some()
        && ev.last_accessed_days_ago->Some_0 >= policy.cold_ia_lookback_days
        && policy.cold_ia_lookback_days > 0 && ev.stored_gib.is_some()
        && ev.stored_gib->Some_0 >= 0 && policy.cold_ia_threshold >= 0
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
        ==> result == Classification::NotAssessed(NotAssessedReason::MissingRate)))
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



}

#[cfg(not(inventory_verus))]
impl CheckId {
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::ColdIaObjects => "ws304.cold_ia_objects",
            CheckId::ArchiveRetrievalBreakeven => "ws304.archive_retrieval_breakeven",
        }
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceKind {
    Object,
    Bucket,
    MultipartUpload,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StorageClass {
    Standard,
    StandardIa,
    OneZoneIa,
    GlacierFlexibleRetrieval,
    DeepArchive,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObjectEvidence {
    pub subject_id: i128,
    pub resource_kind: ResourceKind,
    pub storage_class: StorageClass,
    pub scope_complete: bool,
    pub stored_gib: Option<i128>,
    pub last_accessed_days_ago: Option<i128>,
    pub retrieval_cost_month: Option<i128>,
    pub retention_locked: bool,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ws304Policy {
    pub cold_ia_threshold: i128,
    pub archive_break_even_threshold: i128,
    pub cold_ia_lookback_days: i128,
    pub archive_lookback_days: i128,
}

#[cfg(not(inventory_verus))]
impl Ws304Policy {
    pub const fn default_policy() -> Self {
        Self {
            cold_ia_threshold: 10,
            archive_break_even_threshold: 1,
            cold_ia_lookback_days: 30,
            archive_lookback_days: 90,
        }
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ws304Rates {
    pub ia_per_gib_month: Option<i128>,
    pub archive_per_gib_month: Option<i128>,
}

#[cfg(not(inventory_verus))]
impl Ws304Rates {
    pub const fn resolved(ia_per_gib_month: i128, archive_per_gib_month: i128) -> Self {
        Self {
            ia_per_gib_month: Some(ia_per_gib_month),
            archive_per_gib_month: Some(archive_per_gib_month),
        }
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remediation {
    DeleteObject,
    RestoreAndDelete,
}

#[cfg(not(inventory_verus))]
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

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Priced {
        monthly_savings: i128,
        remediation: Option<Remediation>,
    },
    BelowThreshold {
        monthly_cost: i128,
    },
    NotAssessed(NotAssessedReason),
    NotEligible,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolicyRow {
    pub id: CheckId,
    pub eligible_kind: &'static str,
    pub eligible_classes: &'static [StorageClass],
    pub aws_source: &'static str,
    pub units: &'static str,
    pub evidenced_signal: &'static str,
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
pub(super) fn ws304_consumer_core_input(
    check: CheckId,
    ev: ObjectEvidence,
    policy: Ws304Policy,
) -> Ws304CoreInput {
    let (threshold_hundredths_month, lookback_days) = match check {
        CheckId::ColdIaObjects => (policy.cold_ia_threshold, policy.cold_ia_lookback_days),
        CheckId::ArchiveRetrievalBreakeven => (
            policy.archive_break_even_threshold,
            policy.archive_lookback_days,
        ),
    };
    let resource_kind = match ev.resource_kind {
        ResourceKind::Object => 0,
        ResourceKind::Bucket => 1,
        ResourceKind::MultipartUpload => 2,
    };
    let storage_class = match ev.storage_class {
        StorageClass::Standard => 0,
        StorageClass::StandardIa => 1,
        StorageClass::OneZoneIa => 2,
        StorageClass::GlacierFlexibleRetrieval => 3,
        StorageClass::DeepArchive => 4,
    };
    Ws304CoreInput {
        check: ws304_check_code(check),
        resource_kind,
        storage_class,
        scope_complete: ev.scope_complete,
        stored_gib: ev.stored_gib,
        access_days: ev.last_accessed_days_ago,
        retrieval_cost_hundredths_month: ev.retrieval_cost_month,
        threshold_hundredths_month,
        lookback_days,
    }
}

#[cfg(not(inventory_verus))]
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
        _ => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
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
