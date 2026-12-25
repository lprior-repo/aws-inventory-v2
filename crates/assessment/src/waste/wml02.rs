#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(not(inventory_verus))]
pub const LOOKBACK_HOURS: i128 = 30 * 24;
#[cfg(not(inventory_verus))]
pub mod consumer;

#[cfg(inventory_verus)]
#[path = "wml02/consumer.rs"]
pub mod consumer;

#[cfg(flux)]
extern crate flux_core;

#[path = "wml02/flux_core.rs"]
mod flux_core;

#[cfg(inventory_verus)]
verus! {

pub const LOOKBACK_HOURS: i128 = 30 * 24;

#[cfg(inventory_verus)]
pub open spec fn opt_nonneg_spec(value: Option<i128>) -> bool {
    match value {
        Some(v) => v >= 0,
        None => true,
    }
}

#[cfg(inventory_verus)]
pub open spec fn digest_nonzero_spec(digest: [u8; 32]) -> bool {
    digest[0] != 0 || digest[1] != 0 || digest[2] != 0 || digest[3] != 0
        || digest[4] != 0 || digest[5] != 0 || digest[6] != 0 || digest[7] != 0
        || digest[8] != 0 || digest[9] != 0 || digest[10] != 0 || digest[11] != 0
        || digest[12] != 0 || digest[13] != 0 || digest[14] != 0 || digest[15] != 0
        || digest[16] != 0 || digest[17] != 0 || digest[18] != 0 || digest[19] != 0
        || digest[20] != 0 || digest[21] != 0 || digest[22] != 0 || digest[23] != 0
        || digest[24] != 0 || digest[25] != 0 || digest[26] != 0 || digest[27] != 0
        || digest[28] != 0 || digest[29] != 0 || digest[30] != 0 || digest[31] != 0
}

#[cfg(inventory_verus)]
pub open spec fn quantities_valid_spec(e: MlEvidence) -> bool {
    opt_nonneg_spec(e.committed_spend_usd_micros)
        && opt_nonneg_spec(e.observed_usage_events)
        && (match e.lookback_hours {
            Some(hours) => hours == LOOKBACK_HOURS,
            None => true,
        })
        && (match e.usage_lookback_hours {
            Some(hours) => hours == LOOKBACK_HOURS,
            None => true,
        })
        && (match (e.usage_window_start, e.usage_window_end, e.usage_lookback_hours) {
            (Some(start), Some(end), Some(hours)) => end > start && (end - start) as int == hours,
            _ => true,
        })
        && (match (e.spend_window_start, e.spend_window_end, e.lookback_hours) {
            (Some(start), Some(end), Some(hours)) => end > start && (end - start) as int == hours,
            _ => true,
        })
        && opt_nonneg_spec(e.provisioned_unit_hours)
        && opt_nonneg_spec(e.attached_storage_byte_hours)
        && (match e.attached_storage_resource_digest {
            Some(digest) => digest_nonzero_spec(digest),
            None => true,
        })
        && (match e.attached_storage_owner_digest {
            Some(digest) => digest_nonzero_spec(digest),
            None => true,
        })
}

#[cfg(inventory_verus)]
pub open spec fn check_is_spec(check: CheckId, expected: CheckId) -> bool {
    match (check, expected) {
        (CheckId::UnusedProvisionedBedrockThroughput, CheckId::UnusedProvisionedBedrockThroughput)
        | (CheckId::InactiveNotebook, CheckId::InactiveNotebook) => true,
        _ => false,
    }
}

#[cfg(inventory_verus)]
pub open spec fn check_kind_spec(check: CheckId) -> MlKind {
    match check {
        CheckId::UnusedProvisionedBedrockThroughput => {
            MlKind::BedrockProvisionedThroughput
        }
        CheckId::InactiveNotebook => MlKind::SageMakerNotebook,
    }
}

#[cfg(inventory_verus)]
pub open spec fn digest_equal_spec(left: [u8; 32], right: [u8; 32]) -> bool {
    forall|index: int| 0 <= index < 32 ==> left[index] == right[index]
}
#[cfg(inventory_verus)]
pub open spec fn option_digest_equal_spec(
    left: Option<[u8; 32]>,
    right: Option<[u8; 32]>,
) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => digest_equal_spec(left, right),
        _ => false,
    }
}

#[cfg(inventory_verus)]
pub proof fn option_digest_equal_reflexive_when_present(digest: [u8; 32])
    ensures option_digest_equal_spec(Some(digest), Some(digest)),
{
}

#[cfg(inventory_verus)]
pub open spec fn kind_matches_spec(check: CheckId, kind: MlKind) -> bool {
    match (check, kind) {
        (CheckId::UnusedProvisionedBedrockThroughput, MlKind::BedrockProvisionedThroughput) => true,
        (CheckId::InactiveNotebook, MlKind::SageMakerNotebook) => true,
        _ => false,
    }
}

#[cfg(inventory_verus)]
pub open spec fn positive_spend_classification_spec(delta: i128) -> Classification {
    if delta > 0 {
        Classification::Candidate { lookback_spend_usd_micros: delta }
    } else {
        Classification::BelowThreshold { delta }
    }
}

#[cfg(inventory_verus)]
pub open spec fn unused_delta_spec(e: MlEvidence) -> i128 {
    match e.committed_spend_usd_micros {
        Some(spend) => spend,
        None => 0,
    }
}

#[cfg(inventory_verus)]
pub open spec fn classify_spec(
    check: CheckId,
    e: MlEvidence,
) -> Classification {
    if !kind_matches_spec(check, e.kind) {
        Classification::NotEligible
    } else if e.deployed_resource_digest.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
    } else if !quantities_valid_spec(e) {
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    } else if e.retention_guard {
        Classification::NotAssessed(NotAssessedReason::RetentionProtected)
    } else if check_is_spec(check, CheckId::UnusedProvisionedBedrockThroughput)
        && e.reserved_or_dr_capacity == Some(true)
    {
        Classification::NotEligible
    } else if check_is_spec(check, CheckId::InactiveNotebook) && e.notebook_stopped == Some(false) {
        Classification::NotEligible
    } else if e.committed_spend_usd_micros.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingCommittedSpend)
    } else if e.lookback_hours.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingLookback)
    } else if e.observed_usage_events.is_none()
        || e.usage_deployed_resource_digest.is_none()
        || !option_digest_equal_spec(e.usage_deployed_resource_digest, e.deployed_resource_digest)
        || e.usage_lookback_hours.is_none()
        || e.usage_window_start.is_none()
        || e.usage_window_end.is_none()
        || e.spend_window_start.is_none()
        || e.spend_window_end.is_none()
        || e.usage_lookback_hours != e.lookback_hours
        || e.usage_window_start != e.spend_window_start
        || e.usage_window_end != e.spend_window_end
    {
        Classification::NotAssessed(NotAssessedReason::MissingUsageObservation)
    } else if check_is_spec(check, CheckId::UnusedProvisionedBedrockThroughput)
        && (e.provisioned_unit_hours.is_none() || e.reserved_or_dr_capacity.is_none())
    {
        Classification::NotAssessed(NotAssessedReason::MissingAllocationEvidence)
    } else if check_is_spec(check, CheckId::InactiveNotebook)
        && (e.notebook_stopped.is_none()
            || e.attached_storage_resource_digest.is_none()
            || e.attached_storage_owner_digest.is_none()
            || e.attached_storage_byte_hours.is_none())
    {
        Classification::NotAssessed(NotAssessedReason::MissingNotebookStorageEvidence)
    } else if check_is_spec(check, CheckId::InactiveNotebook)
        && !option_digest_equal_spec(e.attached_storage_owner_digest, e.deployed_resource_digest)
    {
        Classification::NotAssessed(NotAssessedReason::MissingNotebookStorageEvidence)
    } else if check_is_spec(check, CheckId::UnusedProvisionedBedrockThroughput)
        && e.provisioned_unit_hours == Some(0i128)
    {
        Classification::NotEligible
    } else if check_is_spec(check, CheckId::InactiveNotebook)
        && e.attached_storage_byte_hours == Some(0i128)
    {
        Classification::NotEligible
    } else {
        match e.observed_usage_events {
            None => Classification::NotAssessed(NotAssessedReason::MissingUsageObservation),
            Some(usage) if usage > 0 => Classification::NotEligible,
            Some(_) => {
                let spend = unused_delta_spec(e);
                let eligible = spend > 0
                    && ((check_is_spec(check, CheckId::UnusedProvisionedBedrockThroughput)
                        && e.provisioned_unit_hours.unwrap_or(0) > 0
                        && e.reserved_or_dr_capacity == Some(false))
                        || (check_is_spec(check, CheckId::InactiveNotebook)
                            && e.notebook_stopped == Some(true)
                            && !option_digest_equal_spec(
                                e.attached_storage_resource_digest,
                                e.deployed_resource_digest,
                            )
                            && option_digest_equal_spec(
                                e.attached_storage_owner_digest,
                                e.deployed_resource_digest,
                            )
                            && e.attached_storage_byte_hours.unwrap_or(0) > 0));
                if eligible {
                    Classification::Candidate {
                        lookback_spend_usd_micros: spend,
                    }
                } else {
                    Classification::BelowThreshold { delta: spend }
                }
            }
        }
    }
}

#[cfg(inventory_verus)]
pub open spec fn either_side_spec(delta: i128) -> bool {
    match positive_spend_classification_spec(delta) {
        Classification::Candidate { lookback_spend_usd_micros } => {
            lookback_spend_usd_micros == delta && delta > 0
        }
        Classification::BelowThreshold { delta: d } => {
            d == delta && delta <= 0
        }
        _ => false,
    }
}
#[cfg(inventory_verus)]
proof fn positive_spend_classification_spec_true_for_positive_spend(delta: i128)
    requires delta > 0,
    ensures positive_spend_classification_spec(delta)
        == (Classification::Candidate { lookback_spend_usd_micros: delta }),
{
    assert(positive_spend_classification_spec(delta)
        == (Classification::Candidate { lookback_spend_usd_micros: delta }));
}

#[cfg(inventory_verus)]
proof fn positive_spend_classification_spec_not_candidate_for_nonpositive_spend(delta: i128)
    requires delta <= 0,
    ensures positive_spend_classification_spec(delta)
        == (Classification::BelowThreshold { delta }),
{
    assert(positive_spend_classification_spec(delta)
        == (Classification::BelowThreshold { delta }));
}

}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    UnusedProvisionedBedrockThroughput,
    InactiveNotebook,
}

#[cfg(not(inventory_verus))]
impl CheckId {
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::UnusedProvisionedBedrockThroughput => {
                "wml02.unused_provisioned_bedrock_throughput"
            }
            CheckId::InactiveNotebook => "wml02.inactive_sagemaker_notebook",
        }
    }

    pub const fn finding_rule_id(&self) -> &'static [u8] {
        match self {
            CheckId::UnusedProvisionedBedrockThroughput => {
                b"wml02.unused_provisioned_bedrock_throughput"
            }
            CheckId::InactiveNotebook => b"wml02.inactive_sagemaker_notebook",
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MlKind {
    BedrockProvisionedThroughput,
    SageMakerNotebook,
    Other,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MlEvidence {
    pub kind: MlKind,
    pub deployed_resource_digest: Option<[u8; 32]>,
    pub committed_spend_usd_micros: Option<i128>,
    pub observed_usage_events: Option<i128>,
    pub usage_deployed_resource_digest: Option<[u8; 32]>,
    pub usage_lookback_hours: Option<i128>,
    pub usage_window_start: Option<u64>,
    pub usage_window_end: Option<u64>,
    pub spend_window_start: Option<u64>,
    pub spend_window_end: Option<u64>,
    pub lookback_hours: Option<i128>,
    pub provisioned_unit_hours: Option<i128>,
    pub reserved_or_dr_capacity: Option<bool>,
    pub notebook_stopped: Option<bool>,
    pub attached_storage_resource_digest: Option<[u8; 32]>,
    pub attached_storage_owner_digest: Option<[u8; 32]>,
    pub attached_storage_byte_hours: Option<i128>,
    pub retention_guard: bool,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    InvalidQuantity,
    MissingCommittedSpend,
    MissingUsageObservation,
    MissingLookback,
    MissingDeployedIdentity,
    RetentionProtected,
    MissingAllocationEvidence,
    MissingNotebookStorageEvidence,
    ConflictingEvidence,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Candidate { lookback_spend_usd_micros: i128 },
    BelowThreshold { delta: i128 },
    NotAssessed(NotAssessedReason),
    NotEligible,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == positive_spend_classification_spec(delta),
))]
#[cfg_attr(flux, flux::sig(fn(delta: i128) -> Classification))]
pub fn positive_spend_classification(delta: i128) -> Classification {
    if delta > 0 {
        Classification::Candidate {
            lookback_spend_usd_micros: delta,
        }
    } else {
        Classification::BelowThreshold { delta }
    }
}

#[cfg(inventory_verus)]
use vstd::prelude::{proof, verus_exec_expr};

#[cfg(not(inventory_verus))]
macro_rules! wml02_loop {
    (($($condition:tt)*), [$($invariant:tt)*], [$($decreases:tt)*], {$($body:tt)*}) => {
        while $($condition)* { $($body)* }
    };
}

#[cfg(inventory_verus)]
macro_rules! wml02_loop {
    (($($condition:tt)*), [$($invariant:tt)*], [$($decreases:tt)*], {$($body:tt)*}) => {
        verus_exec_expr! {
            while $($condition)*
                invariant $($invariant)*
                decreases $($decreases)*
            { $($body)* }
        }
    };
}

#[cfg_attr(inventory_verus, verifier::loop_isolation(false))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == digest_equal_spec(left, right),
))]
fn digest_equal(left: [u8; 32], right: [u8; 32]) -> bool {
    let mut index = 0usize;
    wml02_loop!((index < 32), [index <= 32, forall|i: int| 0 <= i < index ==> left[i] == right[i]], [32 - index], {
        let Some(left_byte) = left.get(index) else { return false; };
        let Some(right_byte) = right.get(index) else { return false; };
        #[cfg(inventory_verus)]
        proof! {
            assert(left[index as int] == *left_byte);
            assert(right[index as int] == *right_byte);
        }
        if left_byte != right_byte {
            return false;
        }
        index = index.saturating_add(1);
    });
    true
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == option_digest_equal_spec(left, right),
))]
fn option_digest_equal(left: Option<[u8; 32]>, right: Option<[u8; 32]>) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => digest_equal(left, right),
        _ => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == !quantities_valid_spec(e),
))]
fn quantities_are_invalid(e: MlEvidence) -> bool {
    matches!(e.committed_spend_usd_micros, Some(v) if v < 0)
        || matches!(e.observed_usage_events, Some(v) if v < 0)
        || matches!(e.lookback_hours, Some(v) if v != LOOKBACK_HOURS)
        || matches!(e.usage_lookback_hours, Some(v) if v != LOOKBACK_HOURS)
        || matches!((e.usage_window_start, e.usage_window_end, e.usage_lookback_hours), (Some(start), Some(end), Some(hours)) if end <= start || u64::try_from(hours).ok() != end.checked_sub(start))
        || matches!((e.spend_window_start, e.spend_window_end, e.lookback_hours), (Some(start), Some(end), Some(hours)) if end <= start || u64::try_from(hours).ok() != end.checked_sub(start))
        || matches!(e.provisioned_unit_hours, Some(value) if value < 0)
        || matches!(e.attached_storage_byte_hours, Some(value) if value < 0)
        || matches!(e.attached_storage_resource_digest, Some(digest) if !digest_is_nonzero(digest))
        || matches!(e.attached_storage_owner_digest, Some(digest) if !digest_is_nonzero(digest))
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == digest_nonzero_spec(digest),))]
fn digest_is_nonzero(digest: [u8; 32]) -> bool {
    digest[0] != 0
        || digest[1] != 0
        || digest[2] != 0
        || digest[3] != 0
        || digest[4] != 0
        || digest[5] != 0
        || digest[6] != 0
        || digest[7] != 0
        || digest[8] != 0
        || digest[9] != 0
        || digest[10] != 0
        || digest[11] != 0
        || digest[12] != 0
        || digest[13] != 0
        || digest[14] != 0
        || digest[15] != 0
        || digest[16] != 0
        || digest[17] != 0
        || digest[18] != 0
        || digest[19] != 0
        || digest[20] != 0
        || digest[21] != 0
        || digest[22] != 0
        || digest[23] != 0
        || digest[24] != 0
        || digest[25] != 0
        || digest[26] != 0
        || digest[27] != 0
        || digest[28] != 0
        || digest[29] != 0
        || digest[30] != 0
        || digest[31] != 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == unused_delta_spec(e),
))]
fn unused_delta(e: MlEvidence) -> i128 {
    e.committed_spend_usd_micros.unwrap_or_default()
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == check_is_spec(check, expected),
))]
fn check_is(check: CheckId, expected: CheckId) -> bool {
    matches!(
        (check, expected),
        (
            CheckId::UnusedProvisionedBedrockThroughput,
            CheckId::UnusedProvisionedBedrockThroughput,
        ) | (CheckId::InactiveNotebook, CheckId::InactiveNotebook)
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == kind_matches_spec(check, e.kind),
))]
#[cfg_attr(flux, flux::sig(fn(check: CheckId, e: MlEvidence) -> bool[
    (check_is_spec(check, CheckId::UnusedProvisionedBedrockThroughput) && e.kind == MlKind::BedrockProvisionedThroughput)
        || (check_is_spec(check, CheckId::InactiveNotebook) && e.kind == MlKind::SageMakerNotebook)
]))]
fn kind_matches(check: CheckId, e: MlEvidence) -> bool {
    match (check, e.kind) {
        (CheckId::UnusedProvisionedBedrockThroughput, MlKind::BedrockProvisionedThroughput) => {
            flux_core::kind_eligible(1, 1)
        }
        (CheckId::InactiveNotebook, MlKind::SageMakerNotebook) => flux_core::kind_eligible(2, 2),
        _ => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(check, e),
))]
pub fn classify(check: CheckId, e: MlEvidence) -> Classification {
    if !kind_matches(check, e) {
        return Classification::NotEligible;
    }
    if e.deployed_resource_digest.is_none() {
        return Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity);
    }
    if quantities_are_invalid(e) {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if e.retention_guard {
        return Classification::NotAssessed(NotAssessedReason::RetentionProtected);
    }
    if check_is(check, CheckId::UnusedProvisionedBedrockThroughput)
        && e.reserved_or_dr_capacity == Some(true)
    {
        return Classification::NotEligible;
    }
    if check_is(check, CheckId::InactiveNotebook) && e.notebook_stopped == Some(false) {
        return Classification::NotEligible;
    }
    if e.committed_spend_usd_micros.is_none() {
        return Classification::NotAssessed(NotAssessedReason::MissingCommittedSpend);
    }
    if e.lookback_hours.is_none() {
        return Classification::NotAssessed(NotAssessedReason::MissingLookback);
    }
    let Some(usage_events) = e.observed_usage_events else {
        #[cfg(inventory_verus)]
        proof! {
            reveal(classify_spec);
            reveal(quantities_valid_spec);
            assert(quantities_valid_spec(e));
            assert(classify_spec(check, e)
                == Classification::NotAssessed(
                    NotAssessedReason::MissingUsageObservation,
                ));
        }
        return Classification::NotAssessed(NotAssessedReason::MissingUsageObservation);
    };
    if e.usage_deployed_resource_digest.is_none()
        || !option_digest_equal(e.usage_deployed_resource_digest, e.deployed_resource_digest)
        || e.usage_lookback_hours.is_none()
        || e.usage_window_start.is_none()
        || e.usage_window_end.is_none()
        || e.spend_window_start.is_none()
        || e.spend_window_end.is_none()
        || e.usage_lookback_hours != e.lookback_hours
        || e.usage_window_start != e.spend_window_start
        || e.usage_window_end != e.spend_window_end
    {
        #[cfg(inventory_verus)]
        proof! {
            reveal(classify_spec);
            reveal(quantities_valid_spec);
            reveal(option_digest_equal_spec);
            assert(quantities_valid_spec(e));
            assert(classify_spec(check, e)
                == Classification::NotAssessed(
                    NotAssessedReason::MissingUsageObservation,
                ));
        }
        return Classification::NotAssessed(NotAssessedReason::MissingUsageObservation);
    }
    if check_is(check, CheckId::UnusedProvisionedBedrockThroughput)
        && (e.provisioned_unit_hours.is_none() || e.reserved_or_dr_capacity.is_none())
    {
        return Classification::NotAssessed(NotAssessedReason::MissingAllocationEvidence);
    }
    if check_is(check, CheckId::UnusedProvisionedBedrockThroughput)
        && e.provisioned_unit_hours == Some(0)
    {
        return Classification::NotEligible;
    }
    if check_is(check, CheckId::InactiveNotebook)
        && (e.notebook_stopped.is_none()
            || e.attached_storage_resource_digest.is_none()
            || e.attached_storage_owner_digest.is_none()
            || e.attached_storage_byte_hours.is_none())
    {
        return Classification::NotAssessed(NotAssessedReason::MissingNotebookStorageEvidence);
    }
    if check_is(check, CheckId::InactiveNotebook)
        && !option_digest_equal(e.attached_storage_owner_digest, e.deployed_resource_digest)
    {
        return Classification::NotAssessed(NotAssessedReason::MissingNotebookStorageEvidence);
    }
    if check_is(check, CheckId::InactiveNotebook) && e.attached_storage_byte_hours == Some(0i128) {
        return Classification::NotEligible;
    }
    if usage_events > 0 {
        Classification::NotEligible
    } else {
        let (spend_known, spend) = match e.committed_spend_usd_micros {
            Some(spend) => (true, spend),
            None => (false, 0),
        };
        let (usage_known, usage) = match e.observed_usage_events {
            Some(usage) => (true, usage),
            None => (false, 0),
        };
        let (hours_known, hours) = match e.lookback_hours {
            Some(hours) => (true, hours),
            None => (false, 0),
        };
        let identity_present = e.deployed_resource_digest.is_some();
        let usage_binding_matches =
            option_digest_equal(e.usage_deployed_resource_digest, e.deployed_resource_digest)
                && e.usage_lookback_hours == e.lookback_hours
                && e.usage_window_start == e.spend_window_start
                && e.usage_window_end == e.spend_window_end;
        let kind = match e.kind {
            MlKind::BedrockProvisionedThroughput => 1,
            MlKind::SageMakerNotebook => 2,
            MlKind::Other => 0,
        };
        let check_id = check;
        let check = match check {
            CheckId::UnusedProvisionedBedrockThroughput => 1,
            CheckId::InactiveNotebook => 2,
        };
        let eligible = {
            #[cfg(not(inventory_verus))]
            {
                flux_core::eligible_for_savings(flux_core::SavingsInput {
                    check,
                    kind,
                    identity_present,
                    retention_guard: e.retention_guard,
                    spend_known,
                    spend,
                    usage_known,
                    usage,
                    usage_binding_matches,
                    hours_known,
                    hours,
                    allocation_evidence_complete: (check_is(
                        check_id,
                        CheckId::UnusedProvisionedBedrockThroughput,
                    ) && e.provisioned_unit_hours.is_some()
                        && e.reserved_or_dr_capacity.is_some())
                        || (check_is(check_id, CheckId::InactiveNotebook)
                            && e.notebook_stopped.is_some()
                            && e.attached_storage_resource_digest.is_some()
                            && e.attached_storage_byte_hours.is_some()),
                    bedrock_unit_hours: e.provisioned_unit_hours.unwrap_or(0),
                    bedrock_not_reserved_or_dr: e.reserved_or_dr_capacity == Some(false),
                    notebook_stopped: e.notebook_stopped == Some(true),
                    storage_binding_matches: e.attached_storage_resource_digest
                        != e.deployed_resource_digest,
                    storage_owner_matches: e.attached_storage_owner_digest
                        == e.deployed_resource_digest,
                    storage_byte_hours: e.attached_storage_byte_hours.unwrap_or(0),
                })
            }
            #[cfg(inventory_verus)]
            {
                let allocation_evidence_complete =
                    (check_is(check_id, CheckId::UnusedProvisionedBedrockThroughput)
                        && e.provisioned_unit_hours.is_some()
                        && e.reserved_or_dr_capacity.is_some())
                        || (check_is(check_id, CheckId::InactiveNotebook)
                            && e.notebook_stopped.is_some()
                            && e.attached_storage_resource_digest.is_some()
                            && e.attached_storage_byte_hours.is_some());
                let bedrock_unit_hours = e.provisioned_unit_hours.unwrap_or(0);
                let bedrock_not_reserved_or_dr = e.reserved_or_dr_capacity == Some(false);
                let notebook_stopped = e.notebook_stopped == Some(true);
                let storage_binding_matches = !option_digest_equal(
                    e.attached_storage_resource_digest,
                    e.deployed_resource_digest,
                );
                let storage_owner_matches = option_digest_equal(
                    e.attached_storage_owner_digest,
                    e.deployed_resource_digest,
                );
                let storage_byte_hours = e.attached_storage_byte_hours.unwrap_or(0);
                ((check == 1 && kind == 1) || (check == 2 && kind == 2))
                    && identity_present
                    && !e.retention_guard
                    && spend_known
                    && spend > 0
                    && usage_known
                    && usage == 0
                    && usage_binding_matches
                    && hours_known
                    && hours == LOOKBACK_HOURS
                    && allocation_evidence_complete
                    && ((check == 1 && bedrock_unit_hours > 0 && bedrock_not_reserved_or_dr)
                        || (check == 2
                            && notebook_stopped
                            && storage_binding_matches
                            && storage_owner_matches
                            && storage_byte_hours > 0))
            }
        };
        if eligible {
            Classification::Candidate {
                lookback_spend_usd_micros: spend,
            }
        } else {
            Classification::BelowThreshold {
                delta: unused_delta(e),
            }
        }
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MlAssessment {
    items: Vec<(CheckId, Classification)>,
}

#[cfg(not(inventory_verus))]
impl MlAssessment {
    pub fn items(&self) -> &[(CheckId, Classification)] {
        &self.items
    }
}

#[cfg(not(inventory_verus))]
pub fn assess_batch(rows: &[(CheckId, MlEvidence)]) -> MlAssessment {
    let mut conflicted: Vec<[u8; 32]> = Vec::new();
    for (index, (check, evidence)) in rows.iter().enumerate() {
        let Some(digest) = evidence.deployed_resource_digest else {
            continue;
        };
        let conflict = rows.iter().take(index).any(|(prior_check, prior)| {
            prior.deployed_resource_digest == Some(digest)
                && (*prior_check != *check || *prior != *evidence)
        });
        if conflict && !conflicted.contains(&digest) {
            conflicted.push(digest);
        }
    }

    let mut out: Vec<(CheckId, Classification)> = Vec::new();
    let mut seen: Vec<(CheckId, [u8; 32])> = Vec::new();
    for (check, evidence) in rows {
        let Some(digest) = evidence.deployed_resource_digest else {
            out.push((*check, classify(*check, *evidence)));
            continue;
        };
        let binding = (*check, digest);
        if seen.contains(&binding) {
            continue;
        }
        seen.push(binding);
        let classification = if conflicted.contains(&digest) {
            Classification::NotAssessed(NotAssessedReason::ConflictingEvidence)
        } else {
            classify(*check, *evidence)
        };
        out.push((*check, classification));
    }
    MlAssessment { items: out }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOOKBACK_HOURS: i128 = super::LOOKBACK_HOURS;

    fn bedrock(spend: i128, usage: Option<i128>) -> MlEvidence {
        MlEvidence {
            kind: MlKind::BedrockProvisionedThroughput,
            deployed_resource_digest: Some([7; 32]),
            committed_spend_usd_micros: Some(spend),
            observed_usage_events: usage,
            usage_deployed_resource_digest: Some([7; 32]),
            usage_lookback_hours: Some(LOOKBACK_HOURS),
            usage_window_start: Some(1),
            usage_window_end: Some(1 + LOOKBACK_HOURS as u64),
            spend_window_start: Some(1),
            spend_window_end: Some(1 + LOOKBACK_HOURS as u64),
            lookback_hours: Some(LOOKBACK_HOURS),
            provisioned_unit_hours: Some(1),
            reserved_or_dr_capacity: Some(false),
            notebook_stopped: Some(true),
            attached_storage_resource_digest: Some([9; 32]),
            attached_storage_owner_digest: Some([8; 32]),
            attached_storage_byte_hours: Some(1),
            retention_guard: false,
        }
    }

    fn notebook(spend: i128, usage: Option<i128>) -> MlEvidence {
        MlEvidence {
            kind: MlKind::SageMakerNotebook,
            deployed_resource_digest: Some([8; 32]),
            usage_deployed_resource_digest: Some([8; 32]),
            ..bedrock(spend, usage)
        }
    }

    #[test]
    fn unused_provisioned_throughput_is_priced_at_proven_spend() {
        let c = classify(
            CheckId::UnusedProvisionedBedrockThroughput,
            bedrock(50_000_000, Some(0)),
        );
        assert_eq!(
            c,
            Classification::Candidate {
                lookback_spend_usd_micros: 50_000_000
            }
        );
    }

    #[test]
    fn inactive_notebook_is_priced_at_proven_spend() {
        let c = classify(CheckId::InactiveNotebook, notebook(12_340_000, Some(0)));
        assert_eq!(
            c,
            Classification::Candidate {
                lookback_spend_usd_micros: 12_340_000
            }
        );
    }

    #[test]
    fn allocation_and_storage_contract_boundaries_fail_closed() {
        let bedrock_check = CheckId::UnusedProvisionedBedrockThroughput;
        let notebook_check = CheckId::InactiveNotebook;
        let bedrock = bedrock(50_000_000, Some(0));
        let notebook = notebook(12_340_000, Some(0));

        for evidence in [
            MlEvidence {
                provisioned_unit_hours: None,
                ..bedrock
            },
            MlEvidence {
                provisioned_unit_hours: Some(0),
                ..bedrock
            },
            MlEvidence {
                reserved_or_dr_capacity: None,
                ..bedrock
            },
            MlEvidence {
                reserved_or_dr_capacity: Some(true),
                ..bedrock
            },
        ] {
            assert_ne!(
                classify(bedrock_check, evidence),
                Classification::Candidate {
                    lookback_spend_usd_micros: 50_000_000,
                }
            );
        }
        assert_eq!(
            classify(
                notebook_check,
                MlEvidence {
                    attached_storage_resource_digest: None,
                    ..notebook
                }
            ),
            Classification::NotAssessed(NotAssessedReason::MissingNotebookStorageEvidence),
        );
        assert_eq!(
            classify(
                notebook_check,
                MlEvidence {
                    attached_storage_owner_digest: Some([6; 32]),
                    ..notebook
                }
            ),
            Classification::NotAssessed(NotAssessedReason::MissingNotebookStorageEvidence),
        );
        assert_eq!(
            classify(
                notebook_check,
                MlEvidence {
                    notebook_stopped: None,
                    ..notebook
                }
            ),
            Classification::NotAssessed(NotAssessedReason::MissingNotebookStorageEvidence),
        );
    }

    #[test]
    fn notebook_is_not_eligible_for_bedrock_check() {
        assert_eq!(
            classify(
                CheckId::UnusedProvisionedBedrockThroughput,
                notebook(50_000_000, Some(0))
            ),
            Classification::NotEligible
        );
    }

    #[test]
    fn bedrock_is_not_eligible_for_notebook_check() {
        assert_eq!(
            classify(CheckId::InactiveNotebook, bedrock(50_000_000, Some(0))),
            Classification::NotEligible
        );
    }

    #[test]
    fn other_kind_is_not_eligible_for_both_checks() {
        let other = MlEvidence {
            kind: MlKind::Other,
            ..bedrock(50_000_000, Some(0))
        };
        assert_eq!(
            classify(CheckId::UnusedProvisionedBedrockThroughput, other),
            Classification::NotEligible
        );
        assert_eq!(
            classify(CheckId::InactiveNotebook, other),
            Classification::NotEligible
        );
    }

    #[test]
    fn positive_spend_flags() {
        assert_eq!(
            classify(CheckId::InactiveNotebook, notebook(100, Some(0))),
            Classification::Candidate {
                lookback_spend_usd_micros: 100
            }
        );
    }

    #[test]
    fn positive_spend_adjacency_is_consistent_at_batch_boundary() {
        let check = CheckId::UnusedProvisionedBedrockThroughput;
        for (spend, expected) in [
            (0, Classification::BelowThreshold { delta: 0 }),
            (
                1,
                Classification::Candidate {
                    lookback_spend_usd_micros: 1,
                },
            ),
        ] {
            let evidence = bedrock(spend, Some(0));
            assert_eq!(classify(check, evidence), expected);
            let assessment = assess_batch(&[(check, evidence)]);
            assert_eq!(assessment.items(), &[(check, expected)]);
        }
    }

    #[test]
    fn zero_spend_does_not_flag() {
        assert_eq!(
            classify(CheckId::InactiveNotebook, notebook(0, Some(0))),
            Classification::BelowThreshold { delta: 0 }
        );
    }

    #[test]
    fn observed_usage_is_not_eligible_not_priced() {
        assert_eq!(
            classify(
                CheckId::UnusedProvisionedBedrockThroughput,
                bedrock(50_000_000, Some(1)),
            ),
            Classification::NotEligible
        );
        assert_eq!(
            classify(CheckId::InactiveNotebook, notebook(12_340_000, Some(42)),),
            Classification::NotEligible
        );
    }

    #[test]
    fn unobserved_usage_is_missing_usage_observation() {
        assert_eq!(
            classify(
                CheckId::UnusedProvisionedBedrockThroughput,
                bedrock(50_000_000, None),
            ),
            Classification::NotAssessed(NotAssessedReason::MissingUsageObservation)
        );
    }

    #[test]
    fn missing_committed_spend_is_not_assessed() {
        let no_spend = MlEvidence {
            committed_spend_usd_micros: None,
            ..bedrock(50_000_000, Some(0))
        };
        assert_eq!(
            classify(CheckId::UnusedProvisionedBedrockThroughput, no_spend,),
            Classification::NotAssessed(NotAssessedReason::MissingCommittedSpend)
        );
    }

    #[test]
    fn missing_lookback_is_not_assessed() {
        let no_lookback = MlEvidence {
            lookback_hours: None,
            ..bedrock(50_000_000, Some(0))
        };
        assert_eq!(
            classify(CheckId::UnusedProvisionedBedrockThroughput, no_lookback,),
            Classification::NotAssessed(NotAssessedReason::MissingLookback)
        );
        let notebook_no_lookback = MlEvidence {
            lookback_hours: None,
            ..notebook(12_340_000, Some(0))
        };
        assert_eq!(
            classify(CheckId::InactiveNotebook, notebook_no_lookback,),
            Classification::NotAssessed(NotAssessedReason::MissingLookback)
        );
    }

    #[test]
    fn zero_lookback_is_invalid_through_the_external_assessment_boundary() {
        for (check, evidence) in [
            (
                CheckId::UnusedProvisionedBedrockThroughput,
                MlEvidence {
                    lookback_hours: Some(0),
                    ..bedrock(50_000_000, Some(0))
                },
            ),
            (
                CheckId::InactiveNotebook,
                MlEvidence {
                    lookback_hours: Some(0),
                    ..notebook(12_340_000, Some(0))
                },
            ),
        ] {
            let assessment = assess_batch(&[(check, evidence)]);
            assert_eq!(
                assessment.items(),
                &[(
                    check,
                    Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
                )],
                "a zero-hour window must not establish inactivity for {check:?}",
            );
            assert!(matches!(
                assessment.items()[0].1,
                Classification::NotAssessed(_)
            ));
        }
    }

    #[test]
    fn zero_lookback_is_invalid_not_a_vacuous_zero_usage_window() {
        let zero_lookback = MlEvidence {
            lookback_hours: Some(0),
            ..bedrock(50_000_000, Some(0))
        };
        assert_eq!(
            classify(CheckId::UnusedProvisionedBedrockThroughput, zero_lookback,),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
    }

    #[test]
    fn shifted_but_equal_duration_usage_window_is_not_assessed() {
        let shifted_usage = MlEvidence {
            usage_window_start: Some(25),
            usage_window_end: Some(745),
            ..notebook(12_340_000, Some(0))
        };
        assert_eq!(
            classify(CheckId::InactiveNotebook, shifted_usage),
            Classification::NotAssessed(NotAssessedReason::MissingUsageObservation)
        );
        let missing_usage_end = MlEvidence {
            usage_window_end: None,
            ..notebook(12_340_000, Some(0))
        };
        assert_eq!(
            classify(CheckId::InactiveNotebook, missing_usage_end),
            Classification::NotAssessed(NotAssessedReason::MissingUsageObservation)
        );
    }

    #[test]
    fn non_720_hour_window_is_invalid() {
        let short_window = MlEvidence {
            usage_lookback_hours: Some(719),
            usage_window_end: Some(720),
            spend_window_end: Some(720),
            lookback_hours: Some(719),
            ..notebook(12_340_000, Some(0))
        };
        assert_eq!(
            classify(CheckId::InactiveNotebook, short_window),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );

        let long_window = MlEvidence {
            usage_lookback_hours: Some(721),
            usage_window_end: Some(722),
            spend_window_end: Some(722),
            lookback_hours: Some(721),
            ..bedrock(50_000_000, Some(0))
        };
        assert_eq!(
            classify(CheckId::UnusedProvisionedBedrockThroughput, long_window),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
    }

    #[test]
    fn missing_deployed_identity_is_not_assessed() {
        let no_identity = MlEvidence {
            deployed_resource_digest: None,
            ..bedrock(50_000_000, Some(0))
        };
        assert_eq!(
            classify(CheckId::UnusedProvisionedBedrockThroughput, no_identity,),
            Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
        );
    }

    #[test]
    fn negative_quantity_is_invalid_never_savings() {
        let negative = MlEvidence {
            committed_spend_usd_micros: Some(-1),
            ..bedrock(50_000_000, Some(0))
        };
        assert_eq!(
            classify(CheckId::UnusedProvisionedBedrockThroughput, negative,),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
        let negative_usage = MlEvidence {
            observed_usage_events: Some(-1),
            ..notebook(12_340_000, Some(0))
        };
        assert_eq!(
            classify(CheckId::InactiveNotebook, negative_usage,),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
    }

    #[test]
    fn retention_guard_blocks_guidance_with_no_savings() {
        let guarded = MlEvidence {
            retention_guard: true,
            ..bedrock(50_000_000, Some(0))
        };
        assert_eq!(
            classify(CheckId::UnusedProvisionedBedrockThroughput, guarded,),
            Classification::NotAssessed(NotAssessedReason::RetentionProtected)
        );
        let guarded_notebook = MlEvidence {
            retention_guard: true,
            ..notebook(12_340_000, Some(0))
        };
        assert_eq!(
            classify(CheckId::InactiveNotebook, guarded_notebook,),
            Classification::NotAssessed(NotAssessedReason::RetentionProtected)
        );
    }

    #[test]
    fn duplicate_evidence_yields_one_item_per_subject_and_id() {
        let notebook_evidence = notebook(12_340_000, Some(0));
        let bedrock_evidence = bedrock(50_000_000, Some(0));
        let rows = [
            (CheckId::InactiveNotebook, notebook_evidence),
            (CheckId::InactiveNotebook, notebook_evidence),
            (
                CheckId::UnusedProvisionedBedrockThroughput,
                bedrock_evidence,
            ),
            (
                CheckId::UnusedProvisionedBedrockThroughput,
                bedrock_evidence,
            ),
        ];
        let out = assess_batch(&rows);
        assert_eq!(out.items().len(), 2);
        assert_eq!(
            out.items().first().copied(),
            Some((
                CheckId::InactiveNotebook,
                Classification::Candidate {
                    lookback_spend_usd_micros: 12_340_000
                }
            ))
        );
        assert_eq!(
            out.items().get(1).copied(),
            Some((
                CheckId::UnusedProvisionedBedrockThroughput,
                Classification::Candidate {
                    lookback_spend_usd_micros: 50_000_000
                }
            ))
        );
        assert_eq!(out.items().len(), 2);
    }

    #[test]
    fn distinct_check_ids_stay_isolated_in_batch() {
        let rows = [
            (
                CheckId::UnusedProvisionedBedrockThroughput,
                bedrock(50_000_000, Some(0)),
            ),
            (CheckId::InactiveNotebook, notebook(12_340_000, Some(0))),
        ];
        let out = assess_batch(&rows);
        assert_eq!(out.items().len(), 2);
        assert_eq!(
            out.items().first().copied(),
            Some((
                CheckId::UnusedProvisionedBedrockThroughput,
                Classification::Candidate {
                    lookback_spend_usd_micros: 50_000_000
                }
            ))
        );
        assert_eq!(
            out.items().get(1).copied(),
            Some((
                CheckId::InactiveNotebook,
                Classification::Candidate {
                    lookback_spend_usd_micros: 12_340_000
                }
            ))
        );
    }

    #[test]
    fn cross_check_deployed_digest_conflict_is_fail_closed_in_both_orders() {
        let notebook = notebook(12_340_000, Some(0));
        let bedrock = MlEvidence {
            kind: MlKind::BedrockProvisionedThroughput,
            ..notebook
        };
        let rows_a = [
            (CheckId::UnusedProvisionedBedrockThroughput, bedrock),
            (CheckId::InactiveNotebook, notebook),
        ];
        let rows_b = [
            (CheckId::InactiveNotebook, notebook),
            (CheckId::UnusedProvisionedBedrockThroughput, bedrock),
        ];
        for rows in [&rows_a, &rows_b] {
            let out = assess_batch(rows);
            assert_eq!(out.items().len(), 2);
            assert!(out.items().iter().all(|(_, classification)| {
                *classification
                    == Classification::NotAssessed(NotAssessedReason::ConflictingEvidence)
            }));
            assert!(
                out.items()
                    .iter()
                    .all(|(_, c)| matches!(c, Classification::NotAssessed(_)))
            );
        }
    }

    #[test]
    fn missing_identity_rows_are_not_deduped_into_unknown() {
        let no_identity = MlEvidence {
            deployed_resource_digest: None,
            ..notebook(50_000_000, Some(0))
        };
        let rows = [(CheckId::InactiveNotebook, no_identity); 2];
        let out = assess_batch(&rows);
        assert_eq!(out.items().len(), 2);
        assert_eq!(
            out.items().first().map(|item| item.1),
            Some(Classification::NotAssessed(
                NotAssessedReason::MissingDeployedIdentity
            ))
        );
    }

    #[test]
    fn conflicting_duplicate_is_fail_closed_in_both_input_orders() {
        let complete = notebook(12_340_000, Some(0));
        let incomplete = MlEvidence {
            observed_usage_events: None,
            ..complete
        };
        let rows_a = [
            (CheckId::InactiveNotebook, complete),
            (CheckId::InactiveNotebook, incomplete),
        ];
        let rows_b = [
            (CheckId::InactiveNotebook, incomplete),
            (CheckId::InactiveNotebook, complete),
        ];
        for rows in [&rows_a, &rows_b] {
            let out = assess_batch(rows);
            assert_eq!(
                out.items(),
                &[(
                    CheckId::InactiveNotebook,
                    Classification::NotAssessed(NotAssessedReason::ConflictingEvidence),
                )]
            );
            assert!(
                out.items()
                    .iter()
                    .all(|(_, c)| matches!(c, Classification::NotAssessed(_)))
            );
        }
    }

    #[test]
    fn later_adverse_assessment_cannot_reuse_prior_candidate() {
        let success = assess_batch(&[(CheckId::InactiveNotebook, notebook(12_340_000, Some(0)))]);
        assert_eq!(
            success.items(),
            &[(
                CheckId::InactiveNotebook,
                Classification::Candidate {
                    lookback_spend_usd_micros: 12_340_000
                }
            )]
        );
        let adverse = assess_batch(&[(CheckId::InactiveNotebook, notebook(12_340_000, None))]);
        assert_eq!(
            adverse.items(),
            &[(
                CheckId::InactiveNotebook,
                Classification::NotAssessed(NotAssessedReason::MissingUsageObservation),
            )]
        );
        assert!(matches!(
            adverse.items()[0].1,
            Classification::NotAssessed(_)
        ));
    }

    #[test]
    fn check_id_strings_are_stable() {
        assert_eq!(
            CheckId::UnusedProvisionedBedrockThroughput.as_str(),
            "wml02.unused_provisioned_bedrock_throughput"
        );
        assert_eq!(
            CheckId::InactiveNotebook.as_str(),
            "wml02.inactive_sagemaker_notebook"
        );
        assert_eq!(
            CheckId::UnusedProvisionedBedrockThroughput.finding_rule_id(),
            b"wml02.unused_provisioned_bedrock_throughput"
        );
        assert_eq!(
            CheckId::InactiveNotebook.finding_rule_id(),
            b"wml02.inactive_sagemaker_notebook"
        );
    }
}
