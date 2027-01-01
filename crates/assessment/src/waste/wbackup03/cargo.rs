#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    StaleAmiBackingChain,
    DuplicatePolicySchedules,
}

#[cfg(not(inventory_verus))]
labels! { CheckId(self)
    StaleAmiBackingChain => "backup.stale_ami_backing_chain",
    DuplicatePolicySchedules => "backup.duplicate_policy_schedules",
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceKind {
    AmiBackingChain,
    BackupPlan,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Observed<T> {
    Known(T),
    Missing,
    Partial,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProtectionState {
    Unprotected,
    LegalHold,
    VaultLock,
    RetainedPolicy,
}

#[cfg(not(inventory_verus))]
pub use flux_core::{
    DUPLICATE_SCHEDULE_COUNT, DUPLICATE_SCHEDULE_LOOKBACK_DAYS, STALE_AMI_AGE_DAYS,
};
#[cfg(inventory_verus)]
use flux_core::{DUPLICATE_SCHEDULE_COUNT, DUPLICATE_SCHEDULE_LOOKBACK_DAYS, STALE_AMI_AGE_DAYS};

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolicySpec {
    pub id: CheckId,
    pub eligible_kind: ResourceKind,
    pub aws_source: &'static str,
    pub account_region_scope: &'static str,
    pub evidence_unit: &'static str,
    pub signal: &'static str,
    pub threshold: i64,
    pub lookback_days: i64,
    pub exclusions: &'static str,
    pub economic_limit: &'static str,
    pub pricing_authority: &'static str,
    pub pricing_source: &'static str,
    pub pricing_effective_date: &'static str,
    pub pricing_unit: &'static str,
    pub pricing_currency: &'static str,
    pub pricing_scope: &'static str,
    pub remediation: Remediation,
}

#[cfg(not(inventory_verus))]
pub const POLICY_SPECS: [PolicySpec; 2] = [
    PolicySpec {
        id: CheckId::StaleAmiBackingChain,
        eligible_kind: ResourceKind::AmiBackingChain,
        aws_source: AMI_CHAIN_SOURCE,
        account_region_scope: "per AWS account and EC2 region; AMI and every referenced EBS snapshot must share the collected scope",
        evidence_unit: "elapsed UTC days; backing-chain identity is AMI ID -> EBS snapshot IDs",
        signal: "complete AMI-to-EBS backing chain and launch-template reference closure; every AMI CreationDate and backing snapshot StartTime meets the strict UTC age threshold",
        threshold: STALE_AMI_AGE_DAYS,
        lookback_days: STALE_AMI_AGE_DAYS,
        exclusions: "incomplete AMI/snapshot chain, missing UTC boundary or protection state, legal hold, Vault Lock, retained policy; finding is hygiene only",
        economic_limit: "no proven billed incremental snapshot bytes or matching dated regional tier offer; do not claim savings",
        pricing_authority: "none established; no savings assertion",
        pricing_source: "none applicable until billable incremental EBS snapshot quantity is proven",
        pricing_effective_date: "not applicable; no offer selected",
        pricing_unit: "none; snapshot age is not a billed storage quantity",
        pricing_currency: "none; no monetary conversion performed",
        pricing_scope: "none; account, region and storage tier offer applicability are unestablished",
        remediation: Remediation::OwnerReviewStaleAmiChain,
    },
    PolicySpec {
        id: CheckId::DuplicatePolicySchedules,
        eligible_kind: ResourceKind::BackupPlan,
        aws_source: PLAN_SCHEDULE_SOURCE,
        account_region_scope: "per AWS account and AWS Backup region; only plans and rules collected completely within the scope",
        evidence_unit: "identical vault, resource-selector, frequency, expression, and retention rule tuples per plan, counted across distinct rule IDs",
        signal: "complete plan pages and GetBackupPlan rules/selections; count exact matching vault, selector, schedule, and retention tuples across distinct rule IDs",
        threshold: DUPLICATE_SCHEDULE_COUNT,
        lookback_days: DUPLICATE_SCHEDULE_LOOKBACK_DAYS,
        exclusions: "incomplete ListBackupPlans/GetBackupPlan pagination or UTC observation window, missing vault, selector, schedule, retention, or protection state, legal hold, Vault Lock, retained policy; duplicate count is not a billed quantity",
        economic_limit: "configuration hygiene only; rule-pair count is not an AWS Backup billed quantity",
        pricing_authority: "none established; no savings assertion",
        pricing_source: "none applicable; schedule count is not an AWS Backup billed quantity",
        pricing_effective_date: "not applicable; no offer selected",
        pricing_unit: "none; duplicate plan rules do not prove billable usage",
        pricing_currency: "none; no monetary conversion performed",
        pricing_scope: "none; no billed AWS Backup usage scope selected",
        remediation: Remediation::OwnerReviewDuplicateSchedules,
    },
];

#[cfg(not(inventory_verus))]
#[must_use]
pub fn policy_for(check: CheckId) -> Option<&'static PolicySpec> {
    POLICY_SPECS.iter().find(|policy| policy.id == check)
}

#[cfg(not(inventory_verus))]
pub const AMI_CHAIN_SOURCE: &str = "EC2 DescribeImages (ImageId, BlockDeviceMappings.Ebs.SnapshotId, CreationDate); DescribeSnapshots (SnapshotId, StartTime); DescribeLaunchTemplateVersions (all current versions and referenced AMI IDs)";
#[cfg(not(inventory_verus))]
pub const PLAN_SCHEDULE_SOURCE: &str = "AWS Backup ListBackupPlans (pagination); GetBackupPlan (Rules.ScheduleExpression, Rules.ScheduleFrequency, Rules.TargetBackupVaultName, Rules.Lifecycle.DeleteAfterDays); GetBackupSelection (ListOfTags, Resources, NotResources, IamRoleArn)";

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoreOutcome {
    Waste {
        age_days: i64,
    },
    ExclusionProtected {
        state: ProtectionState,
    },
    BelowAgeThreshold {
        newest_age_days: i64,
    },
    UniqueSchedule {
        occurrence_count: i64,
    },
    IncompleteChainCoverage {
        window_end_epoch_day: i64,
    },
    IncompletePlanCoverage {
        window_end_epoch_day: i64,
    },
    IncompleteScheduleCoverage {
        window_end_epoch_day: i64,
    },
    MissingChainWindowStart,
    MissingChainWindowEnd,
    MissingChainCompleteness,
    MissingChainEntries,
    MissingNewestSnapshot,
    MissingAmiCreationDate,
    MissingLaunchTemplateReferences,
    LiveLaunchTemplateReference,
    BelowAmiAgeThreshold {
        ami_age_days: i64,
    },
    MissingPlanWindowStart,
    MissingBackupPlanWindowEnd,
    MissingBackupPlanEntries,
    MissingBackupPlanSchedules,
    MissingSchedulePairs,
    DistinctScheduleValue,
    MissingProtectionState,
    InvalidObservation {
        newest_epoch_day: i64,
        lookback_epoch_day: i64,
    },
    ArithmeticOverflow,
}

#[cfg(inventory_verus)]
include!("cargo/specs.rs");
#[cfg(not(inventory_verus))]
#[path = "cargo/native_types.rs"]
mod native_types;

#[path = "flux_core.rs"]
mod flux_core;

#[cfg(not(inventory_verus))]
pub use native_types::*;

#[cfg_attr(inventory_verus, verifier::when_used_as_spec(age_from_spec))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == age_from_spec(day, window_end),
    result.is_some() == (0 <= window_end as int - day as int
        && window_end as int - day as int <= i64::MAX as int),
    result.is_some() ==> result->Some_0 as int == window_end as int - day as int,
))]
fn age_from(day: i64, window_end: i64) -> Option<i64> {
    let age = window_end.checked_sub(day)?;
    if age >= 0 { Some(age) } else { None }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    days.len() == 0 ==> result == Observed::<i64>::Missing,
    days.len() > 0 ==> exists|position: int| 0 <= position < days.len()
        && result == Observed::Known(days[position])
        && forall|other: int| 0 <= other < days.len() ==> days[other] <= days[position],
))]
#[allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "The is_empty check proves index 0 is in bounds and the loop guard keeps index below len before incrementing"
)]
pub(crate) fn newest_epoch_day(days: &[i64]) -> Observed<i64> {
    if days.is_empty() {
        return Observed::Missing;
    }
    let mut index = 1;
    let mut newest = days[0];
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            1 <= index <= days.len(),
            exists|position: int| 0 <= position < index && newest == days[position],
            forall|other: int| 0 <= other < index ==> days[other] <= newest,
        decreases days.len() - index,
    ))]
    while index < days.len() {
        if days[index] > newest {
            newest = days[index];
        }
        index += 1;
    }
    Observed::Known(newest)
}

#[cfg_attr(
    inventory_verus,
    verifier::when_used_as_spec(classify_stale_ami_chain_spec)
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_stale_ami_chain_spec(
        newest_snapshot_epoch_day,
        newest_ami_creation_epoch_day,
        live_launch_template_reference,
        window,
        chain_complete,
        chain_nonempty,
        protection,
    ),
))]
#[must_use]
pub fn classify_stale_ami_chain(
    newest_snapshot_epoch_day: Observed<i64>,
    newest_ami_creation_epoch_day: Observed<i64>,
    live_launch_template_reference: Observed<bool>,
    window: (Observed<i64>, Observed<i64>),
    chain_complete: Observed<bool>,
    chain_nonempty: Observed<bool>,
    protection: Observed<ProtectionState>,
) -> CoreOutcome {
    let (window_start, window_end) = window;
    let chain_outcome = classify_stale_ami(
        newest_snapshot_epoch_day,
        window_start,
        window_end,
        chain_complete,
        chain_nonempty,
        protection,
    );
    if !matches!(chain_outcome, CoreOutcome::Waste { .. }) {
        return chain_outcome;
    }
    let end = match window_end {
        Observed::Known(end) => end,
        Observed::Missing | Observed::Partial => return CoreOutcome::MissingChainWindowEnd,
    };
    let ami_day = match newest_ami_creation_epoch_day {
        Observed::Known(day) if day <= end => day,
        Observed::Known(day) => {
            return CoreOutcome::InvalidObservation {
                newest_epoch_day: day,
                lookback_epoch_day: end,
            };
        }
        Observed::Missing | Observed::Partial => return CoreOutcome::MissingAmiCreationDate,
    };
    match live_launch_template_reference {
        Observed::Missing | Observed::Partial => {
            return CoreOutcome::MissingLaunchTemplateReferences;
        }
        Observed::Known(true) => return CoreOutcome::LiveLaunchTemplateReference,
        Observed::Known(false) => {}
    }
    let ami_age = match i128::from(end).checked_sub(i128::from(ami_day)) {
        Some(age) if age >= 0 && age <= i128::from(i64::MAX) => match i64::try_from(age) {
            Ok(resolved_age) => resolved_age,
            Err(_) => return CoreOutcome::ArithmeticOverflow,
        },
        Some(_) => return CoreOutcome::ArithmeticOverflow,
        None => return CoreOutcome::ArithmeticOverflow,
    };
    if !flux_core::stale_ami_age_is_eligible(ami_age) {
        return CoreOutcome::BelowAmiAgeThreshold {
            ami_age_days: ami_age,
        };
    }
    chain_outcome
}

#[cfg_attr(inventory_verus, verifier::when_used_as_spec(classify_stale_ami_spec))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_stale_ami_spec(
        newest_epoch_day,
        window_start,
        window_end,
        chain_complete,
        chain_nonempty,
        protection,
    ),
))]
#[must_use]
pub fn classify_stale_ami(
    newest_epoch_day: Observed<i64>,
    window_start: Observed<i64>,
    window_end: Observed<i64>,
    chain_complete: Observed<bool>,
    chain_nonempty: Observed<bool>,
    protection: Observed<ProtectionState>,
) -> CoreOutcome {
    let (start, end) = match (window_start, window_end) {
        (Observed::Known(start), Observed::Known(end)) if start <= end => (start, end),
        (Observed::Known(start), Observed::Known(end)) => {
            return CoreOutcome::InvalidObservation {
                newest_epoch_day: start,
                lookback_epoch_day: end,
            };
        }
        (Observed::Missing | Observed::Partial, _) => return CoreOutcome::MissingChainWindowStart,
        (_, Observed::Missing | Observed::Partial) => return CoreOutcome::MissingChainWindowEnd,
    };
    if !matches!(
        i128::from(end).checked_sub(i128::from(start)),
        Some(days) if days >= i128::from(STALE_AMI_AGE_DAYS)
    ) {
        return CoreOutcome::IncompleteChainCoverage {
            window_end_epoch_day: end,
        };
    }
    match chain_complete {
        Observed::Known(true) => {
            classify_complete_chain(newest_epoch_day, start, end, chain_nonempty, protection)
        }
        Observed::Known(false) => CoreOutcome::IncompleteChainCoverage {
            window_end_epoch_day: end,
        },
        Observed::Missing | Observed::Partial => CoreOutcome::MissingChainCompleteness,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_complete_chain_spec(newest, start, end, nonempty, protection),
))]
fn classify_complete_chain(
    newest: Observed<i64>,
    start: i64,
    end: i64,
    nonempty: Observed<bool>,
    protection: Observed<ProtectionState>,
) -> CoreOutcome {
    match nonempty {
        Observed::Known(false) => classify_empty_chain(protection),
        Observed::Known(true) => classify_newest_snapshot(newest, start, end, protection),
        Observed::Missing | Observed::Partial => CoreOutcome::MissingChainEntries,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_empty_chain_spec(protection),
))]
fn classify_empty_chain(protection: Observed<ProtectionState>) -> CoreOutcome {
    match protection {
        Observed::Known(_) => CoreOutcome::MissingNewestSnapshot,
        Observed::Missing | Observed::Partial => CoreOutcome::MissingProtectionState,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_newest_snapshot_spec(newest, start, end, protection),
))]
fn classify_newest_snapshot(
    newest: Observed<i64>,
    start: i64,
    end: i64,
    protection: Observed<ProtectionState>,
) -> CoreOutcome {
    let day = match newest {
        Observed::Known(day) if day <= end => day,
        Observed::Known(day) => {
            return CoreOutcome::InvalidObservation {
                newest_epoch_day: day,
                lookback_epoch_day: start,
            };
        }
        Observed::Missing | Observed::Partial => return CoreOutcome::MissingNewestSnapshot,
    };
    let age = match age_from(day, end) {
        Some(age) => age,
        None => return CoreOutcome::ArithmeticOverflow,
    };
    match protection {
        Observed::Known(ProtectionState::Unprotected)
            if flux_core::stale_ami_age_is_eligible(age) =>
        {
            CoreOutcome::Waste { age_days: age }
        }
        Observed::Known(ProtectionState::Unprotected) => CoreOutcome::BelowAgeThreshold {
            newest_age_days: age,
        },
        Observed::Known(state) => CoreOutcome::ExclusionProtected { state },
        Observed::Missing | Observed::Partial => CoreOutcome::MissingProtectionState,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (left@ =~= right@),
))]
fn bytes_equal(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut index = 0;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= left.len(),
            left.len() == right.len(),
            forall|position: int| 0 <= position < index ==> left@[position] == right@[position],
        decreases left.len() - index,
    ))]
    while index < left.len() {
        let (Some(left_byte), Some(right_byte)) = (left.get(index), right.get(index)) else {
            return false;
        };
        if left_byte != right_byte {
            return false;
        }
        let Some(next_index) = index.checked_add(1) else {
            return false;
        };
        index = next_index;
    }
    #[cfg(inventory_verus)]
    proof! {
        assert(left@ =~= right@);
    }
    true
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.0 == duplicate_rule_pair_count_spec(rule_ids@, frequencies@, expressions@).0,
    result.1 as int == duplicate_rule_pair_count_spec(rule_ids@, frequencies@, expressions@).1,
))]
pub(crate) fn duplicate_rule_pair_count(
    rule_ids: Vec<Vec<u8>>,
    frequencies: Vec<Vec<u8>>,
    expressions: Vec<Vec<u8>>,
) -> (bool, i64) {
    let Ok(rule_count) = i64::try_from(rule_ids.len()) else {
        return (false, -1);
    };
    if rule_ids.len() != frequencies.len() || rule_ids.len() != expressions.len() {
        #[cfg(inventory_verus)]
        proof! {
            assert(rule_ids@.len() != frequencies@.len() || rule_ids@.len() != expressions@.len());
            assert(!duplicate_rule_pair_count_is_valid(rule_ids@, frequencies@, expressions@));
        }
        return (false, -1);
    }
    let mut validation_index = 0;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            validation_index <= rule_ids.len(),
            rule_ids.len() == frequencies.len(),
            rule_ids.len() == expressions.len(),
            forall|item: int| 0 <= item < validation_index ==>
                rule_ids@[item].len() > 0
                    && frequencies@[item].len() > 0
                    && expressions@[item].len() > 0,
            forall|left: int, right: int| 0 <= left < right < validation_index ==>
                !bytes_equal_spec(rule_ids@[right]@, rule_ids@[left]@),
        decreases rule_ids.len() - validation_index,
    ))]
    while validation_index < rule_ids.len() {
        let (Some(rule_id), Some(frequency), Some(expression)) = (
            rule_ids.get(validation_index),
            frequencies.get(validation_index),
            expressions.get(validation_index),
        ) else {
            return (false, -1);
        };
        if rule_id.is_empty() || frequency.is_empty() || expression.is_empty() {
            #[cfg(inventory_verus)]
            proof! {
                assert(!duplicate_rule_pair_count_is_valid(rule_ids@, frequencies@, expressions@));
            }
            return (false, -1);
        }
        let mut prior = 0;
        #[cfg_attr(inventory_verus, verus_spec(
            invariant
                prior <= validation_index,
                validation_index < rule_ids.len(),
                forall|item: int| 0 <= item < prior ==>
                    !bytes_equal_spec(rule_ids@[validation_index as int]@, rule_ids@[item]@),
            decreases validation_index - prior,
        ))]
        while prior < validation_index {
            let (Some(current_rule_id), Some(prior_rule_id)) =
                (rule_ids.get(validation_index), rule_ids.get(prior))
            else {
                return (false, -1);
            };
            if bytes_equal(current_rule_id, prior_rule_id) {
                #[cfg(inventory_verus)]
                proof! {
                    assert(bytes_equal_spec(
                        rule_ids@[validation_index as int]@,
                        rule_ids@[prior as int]@,
                    ));
                    assert(0 <= prior < validation_index as int);
                    reveal(duplicate_rule_pair_count_is_valid);
                    assert(bytes_equal_spec(
                        rule_ids@[prior as int]@,
                        rule_ids@[validation_index as int]@,
                    ));
                    assert(!duplicate_rule_pair_count_is_valid(rule_ids@, frequencies@, expressions@));
                }
                return (false, -1);
            }
            let Some(next_prior) = prior.checked_add(1) else {
                return (false, -1);
            };
            prior = next_prior;
        }
        #[cfg(inventory_verus)]
        proof! {
            assert forall|left: int, right: int|
                0 <= left < right < validation_index + 1 implies
                    !bytes_equal_spec(rule_ids@[right]@, rule_ids@[left]@) by {
                if right < validation_index {
                    assert(!bytes_equal_spec(rule_ids@[right]@, rule_ids@[left]@));
                } else {
                    assert(right == validation_index);
                    assert(!bytes_equal_spec(
                        rule_ids@[right]@,
                        rule_ids@[left]@,
                    ));
                }
            }
        }
        let Some(next_validation_index) = validation_index.checked_add(1) else {
            return (false, -1);
        };
        validation_index = next_validation_index;
    }
    #[cfg(inventory_verus)]
    proof! {
        assert(duplicate_rule_pair_count_is_valid(rule_ids@, frequencies@, expressions@)) by {
            assert forall|position: int| 0 <= position < rule_ids.len() implies
                rule_ids@[position].len() > 0
                    && frequencies@[position].len() > 0
                    && expressions@[position].len() > 0 by {
                assert(position < validation_index);
            }
            assert forall|left: int, right: int|
                0 <= left < right < rule_ids.len() implies
                    !bytes_equal_spec(rule_ids@[right]@, rule_ids@[left]@) by {
                assert(right < validation_index);
            }
        }
    }
    let mut index = 0;
    let mut max_count = 0;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= rule_ids.len(),
            max_count <= rule_ids.len(),
            rule_ids.len() == frequencies.len(),
            rule_ids.len() == expressions.len(),
            max_count as int == schedule_pair_max_occurrences_before(
                byte_rows(frequencies@), byte_rows(expressions@), index as int,
            ),
            duplicate_rule_pair_count_is_valid(rule_ids@, frequencies@, expressions@),
        decreases rule_ids.len() - index,
    ))]
    while index < rule_ids.len() {
        let mut count: usize = 0;
        let mut next = 0;
        #[cfg_attr(inventory_verus, verus_spec(
            invariant
                next <= rule_ids.len(),
                index < rule_ids.len(),
                count <= next,
                count <= rule_ids.len(),
                rule_ids.len() == frequencies.len(),
                rule_ids.len() == expressions.len(),
                duplicate_rule_pair_count_is_valid(rule_ids@, frequencies@, expressions@),
                count as int == schedule_pair_occurrences_from(
                    byte_rows(frequencies@), byte_rows(expressions@), index as int, 0,
                ) - schedule_pair_occurrences_from(
                    byte_rows(frequencies@), byte_rows(expressions@), index as int, next as int,
                ),
            decreases rule_ids.len() - next,
        ))]
        while next < rule_ids.len() {
            let (Some(current_frequency), Some(next_frequency)) =
                (frequencies.get(index), frequencies.get(next))
            else {
                return (false, -1);
            };
            let (Some(current_expression), Some(next_expression)) =
                (expressions.get(index), expressions.get(next))
            else {
                return (false, -1);
            };
            let frequency_matches = bytes_equal(current_frequency, next_frequency);
            let expression_matches = bytes_equal(current_expression, next_expression);
            if frequency_matches && expression_matches {
                #[cfg(inventory_verus)]
                proof! {
                    assert(bytes_equal_spec(
                        byte_rows(frequencies@)[index as int],
                        byte_rows(frequencies@)[next as int],
                    ));
                    assert(bytes_equal_spec(
                        byte_rows(expressions@)[index as int],
                        byte_rows(expressions@)[next as int],
                    ));
                    assert(schedule_pair_occurrences_from(
                        byte_rows(frequencies@), byte_rows(expressions@), index as int, next as int,
                    ) == 1 + schedule_pair_occurrences_from(
                        byte_rows(frequencies@), byte_rows(expressions@), index as int, (next + 1) as int,
                    ));
                }
                let Some(incremented) = count.checked_add(1) else {
                    return (false, -1);
                };
                count = incremented;
            }
            let Some(next_position) = next.checked_add(1) else {
                return (false, -1);
            };
            next = next_position;
        }
        #[cfg(inventory_verus)]
        proof! {
            assert(count as int == schedule_pair_occurrences(
                byte_rows(frequencies@), byte_rows(expressions@), index as int,
            ));
            assert(schedule_pair_max_occurrences_before(
                byte_rows(frequencies@), byte_rows(expressions@), (index + 1) as int,
            ) == if count as int > max_count as int { count as int } else { max_count as int });
        }
        if count > max_count {
            max_count = count;
        }
        let Some(next_index) = index.checked_add(1) else {
            return (false, -1);
        };
        index = next_index;
    }
    let Ok(maximum) = i64::try_from(max_count) else {
        return (false, -1);
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(duplicate_rule_pair_count_is_valid(rule_ids@, frequencies@, expressions@));
        assert(max_count as int == schedule_pair_max_occurrences_before(
            byte_rows(frequencies@), byte_rows(expressions@), rule_ids.len() as int,
        ));
    }
    if max_count >= 2 {
        (true, maximum)
    } else {
        (false, rule_count)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
pub struct DerivedSchedulePair {
    pub active: Observed<bool>,
    pub rule_id: Vec<u8>,
    pub frequency: Vec<u8>,
    pub expression: Vec<u8>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == derived_outcome_spec(old(pairs)@),
))]
#[allow(
    clippy::arithmetic_side_effects,
    reason = "The loop guard pairs.len() > 0 proves the subtraction of one cannot underflow before each removal"
)]
pub(crate) fn derive_active_schedule_pairs(
    pairs: &mut Vec<DerivedSchedulePair>,
) -> (Observed<bool>, Observed<i64>) {
    let mut rule_ids: Vec<Vec<u8>> = Vec::with_capacity(pairs.len());
    let mut frequencies: Vec<Vec<u8>> = Vec::with_capacity(pairs.len());
    let mut expressions: Vec<Vec<u8>> = Vec::with_capacity(pairs.len());
    #[cfg(inventory_verus)]
    proof_decl! { let ghost original = pairs@; }
    let mut missing = false;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            pairs@.len() <= original.len(),
            forall|item: int| 0 <= item < pairs@.len() ==> pairs@[item] == original[item],
            rule_ids@ == active_rule_ids(original, pairs@.len() as int),
            frequencies@ == active_frequencies(original, pairs@.len() as int),
            expressions@ == active_expressions(original, pairs@.len() as int),
            !missing ==> forall|item: int| pairs@.len() <= item < original.len() ==>
                original[item].active != Observed::Missing
                    && original[item].active != Observed::Partial,
            missing ==> exists|i: int| 0 <= i < original.len()
                && (original[i].active == Observed::Missing
                    || original[i].active == Observed::Partial),
        decreases pairs.len(),
    ))]
    while !pairs.is_empty() {
        let last = pairs.len() - 1;
        #[cfg(inventory_verus)]
        proof! {
            assert(pairs@[last as int] == original[last as int]);
        }
        let pair = pairs.remove(last);
        #[cfg(inventory_verus)]
        proof! {
            assert(original[pairs@.len() as int].active == pair.active);
        }
        match pair.active {
            Observed::Missing | Observed::Partial => {
                #[cfg(inventory_verus)]
                proof! {
                    assert(0 <= (pairs@.len() as int) && (pairs@.len() as int) < original.len());
                    assert(original[pairs@.len() as int].active == Observed::Missing
                        || original[pairs@.len() as int].active == Observed::Partial);
                }
                missing = true;
            }
            Observed::Known(active) => {
                if active {
                    rule_ids.push(pair.rule_id);
                    frequencies.push(pair.frequency);
                    expressions.push(pair.expression);
                }
            }
        }
    }
    if missing {
        #[cfg(inventory_verus)]
        proof! {
            reveal(derived_outcome_spec);
            assert(derived_outcome_spec(original) == (Observed::Missing, Observed::Missing));
        }
        return (Observed::Missing, Observed::Missing);
    }
    #[cfg(inventory_verus)]
    proof! {
        assert(pairs@.len() == 0);
        assert(rule_ids@ == active_rule_ids(original, 0));
        assert(frequencies@ == active_frequencies(original, 0));
        assert(expressions@ == active_expressions(original, 0));
        reveal(derived_outcome_spec);
    }
    let (duplicate, count) = duplicate_rule_pair_count(rule_ids, frequencies, expressions);
    if count < 0 {
        return (Observed::Missing, Observed::Missing);
    }
    (Observed::Known(duplicate), Observed::Known(count))
}

#[cfg(not(inventory_verus))]
mod schedule_pair_identity {
    use super::{BackupSchedulePair, DerivedSchedulePair, Observed, derive_active_schedule_pairs};

    fn schedule_identity_bytes(pair: &BackupSchedulePair) -> Vec<u8> {
        let mut identity = Vec::new();
        for field in [
            pair.vault_id.as_bytes(),
            pair.resource_selector_id.as_bytes(),
            pair.frequency.as_bytes(),
            pair.expression.as_bytes(),
        ] {
            identity.extend_from_slice(&field.len().to_le_bytes());
            identity.extend_from_slice(field);
        }
        identity.extend_from_slice(&pair.retention_days.to_le_bytes());
        identity
    }

    pub(super) fn derive(
        observed: &Observed<Vec<BackupSchedulePair>>,
    ) -> (Observed<bool>, Observed<i64>) {
        let Observed::Known(pairs) = observed else {
            return (Observed::Missing, Observed::Missing);
        };
        let mut identities = Vec::with_capacity(pairs.len());
        for pair in pairs {
            if pair.rule_id.is_empty()
                || pair.vault_id.is_empty()
                || pair.resource_selector_id.is_empty()
                || pair.frequency.is_empty()
                || pair.expression.is_empty()
                || pair.retention_days < 0
            {
                return (Observed::Missing, Observed::Missing);
            }
            let active = pair.active;
            let (rule_id, frequency, expression) = if active == Observed::Known(true) {
                (
                    pair.rule_id.as_bytes().to_vec(),
                    schedule_identity_bytes(pair),
                    pair.expression.as_bytes().to_vec(),
                )
            } else {
                (Vec::new(), Vec::new(), Vec::new())
            };
            identities.push(DerivedSchedulePair {
                active,
                rule_id,
                frequency,
                expression,
            });
        }
        derive_active_schedule_pairs(&mut identities)
    }
}

#[cfg_attr(
    inventory_verus,
    verifier::when_used_as_spec(classify_duplicate_schedules_spec)
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_duplicate_schedules_spec(
        window_start,
        window_end,
        entries_complete,
        schedules_complete,
        schedule_value,
        occurrence_count,
        protection,
    ),
))]
pub(crate) fn classify_duplicate_schedules(
    window_start: Observed<i64>,
    window_end: Observed<i64>,
    entries_complete: Observed<bool>,
    schedules_complete: Observed<bool>,
    schedule_value: Observed<bool>,
    occurrence_count: Observed<i64>,
    protection: Observed<ProtectionState>,
) -> CoreOutcome {
    let (start, end) = match (window_start, window_end) {
        (Observed::Known(start), Observed::Known(end)) if start <= end => (start, end),
        (Observed::Known(start), Observed::Known(end)) => {
            return CoreOutcome::InvalidObservation {
                newest_epoch_day: start,
                lookback_epoch_day: end,
            };
        }
        (Observed::Missing | Observed::Partial, _) => return CoreOutcome::MissingPlanWindowStart,
        (_, Observed::Missing | Observed::Partial) => {
            return CoreOutcome::MissingBackupPlanWindowEnd;
        }
    };
    if !matches!(
        i128::from(end).checked_sub(i128::from(start)),
        Some(days) if days >= i128::from(DUPLICATE_SCHEDULE_LOOKBACK_DAYS)
    ) {
        return CoreOutcome::IncompletePlanCoverage {
            window_end_epoch_day: end,
        };
    }
    match entries_complete {
        Observed::Missing | Observed::Partial => CoreOutcome::MissingBackupPlanEntries,
        Observed::Known(false) => CoreOutcome::IncompletePlanCoverage {
            window_end_epoch_day: end,
        },
        Observed::Known(true) => match schedules_complete {
            Observed::Missing | Observed::Partial => CoreOutcome::MissingBackupPlanSchedules,
            Observed::Known(false) => CoreOutcome::IncompleteScheduleCoverage {
                window_end_epoch_day: end,
            },
            Observed::Known(true) => match schedule_value {
                Observed::Missing | Observed::Partial => CoreOutcome::MissingSchedulePairs,
                Observed::Known(false) => match occurrence_count {
                    Observed::Missing | Observed::Partial => CoreOutcome::MissingSchedulePairs,
                    Observed::Known(0) => CoreOutcome::DistinctScheduleValue,
                    Observed::Known(n) if !flux_core::duplicate_schedule_count_is_valid(n) => {
                        CoreOutcome::InvalidObservation {
                            newest_epoch_day: n,
                            lookback_epoch_day: 1,
                        }
                    }
                    Observed::Known(n) if n < DUPLICATE_SCHEDULE_COUNT => {
                        CoreOutcome::UniqueSchedule {
                            occurrence_count: n,
                        }
                    }
                    Observed::Known(_) => CoreOutcome::DistinctScheduleValue,
                },
                Observed::Known(true) => match occurrence_count {
                    Observed::Missing | Observed::Partial => CoreOutcome::MissingSchedulePairs,
                    Observed::Known(0) => CoreOutcome::InvalidObservation {
                        newest_epoch_day: 0,
                        lookback_epoch_day: 1,
                    },
                    Observed::Known(n) if !flux_core::duplicate_schedule_count_is_valid(n) => {
                        CoreOutcome::InvalidObservation {
                            newest_epoch_day: n,
                            lookback_epoch_day: 1,
                        }
                    }
                    Observed::Known(n) if !flux_core::duplicate_schedule_count_is_eligible(n) => {
                        CoreOutcome::UniqueSchedule {
                            occurrence_count: n,
                        }
                    }
                    Observed::Known(_) => match protection {
                        Observed::Missing | Observed::Partial => {
                            CoreOutcome::MissingProtectionState
                        }
                        Observed::Known(ProtectionState::Unprotected) => {
                            CoreOutcome::Waste { age_days: 0 }
                        }
                        Observed::Known(state) => CoreOutcome::ExclusionProtected { state },
                    },
                },
            },
        },
    }
}

#[cfg(not(inventory_verus))]
mod native {
    use super::{
        AMI_CHAIN_SOURCE, CheckId, CheckResult, CoreOutcome, DUPLICATE_SCHEDULE_COUNT,
        DUPLICATE_SCHEDULE_LOOKBACK_DAYS, Disposition, EconomicEffect, EvidenceSummary,
        FindingClass, FindingReason, MissingField, NoEconomicClaimReason, NoFindingReason,
        NotAssessedReason, Observed, PLAN_SCHEDULE_SOURCE, PredicateObserved, Remediation,
        ResourceKind, STALE_AMI_AGE_DAYS, Wbackup03Evidence, classify_duplicate_schedules,
        classify_stale_ami_chain, newest_epoch_day, policy_for, schedule_pair_identity,
    };

    fn finding_reason_for(check: CheckId) -> FindingReason {
        match check {
            CheckId::StaleAmiBackingChain => FindingReason::StaleAmiBackingChain,
            CheckId::DuplicatePolicySchedules => FindingReason::DuplicatePolicySchedules,
        }
    }

    fn remediation_for(check: CheckId, outcome: &CoreOutcome) -> Option<Remediation> {
        match outcome {
            CoreOutcome::Waste { .. } => match check {
                CheckId::StaleAmiBackingChain => Some(Remediation::OwnerReviewStaleAmiChain),
                CheckId::DuplicatePolicySchedules => {
                    Some(Remediation::OwnerReviewDuplicateSchedules)
                }
            },
            CoreOutcome::ExclusionProtected { .. }
            | CoreOutcome::BelowAgeThreshold { .. }
            | CoreOutcome::DistinctScheduleValue
            | CoreOutcome::UniqueSchedule { .. }
            | CoreOutcome::IncompleteChainCoverage { .. }
            | CoreOutcome::IncompletePlanCoverage { .. }
            | CoreOutcome::IncompleteScheduleCoverage { .. }
            | CoreOutcome::MissingChainWindowStart
            | CoreOutcome::MissingChainWindowEnd
            | CoreOutcome::MissingChainCompleteness
            | CoreOutcome::MissingChainEntries
            | CoreOutcome::MissingNewestSnapshot
            | CoreOutcome::MissingAmiCreationDate
            | CoreOutcome::MissingLaunchTemplateReferences
            | CoreOutcome::LiveLaunchTemplateReference
            | CoreOutcome::BelowAmiAgeThreshold { .. }
            | CoreOutcome::MissingPlanWindowStart
            | CoreOutcome::MissingBackupPlanWindowEnd
            | CoreOutcome::MissingBackupPlanEntries
            | CoreOutcome::MissingBackupPlanSchedules
            | CoreOutcome::MissingSchedulePairs
            | CoreOutcome::MissingProtectionState
            | CoreOutcome::InvalidObservation { .. }
            | CoreOutcome::ArithmeticOverflow => None,
        }
    }

    fn effect_for(check: CheckId, outcome: &CoreOutcome) -> EconomicEffect {
        match (check, outcome) {
            (CheckId::StaleAmiBackingChain, CoreOutcome::Waste { .. }) => {
                EconomicEffect::NoEconomicClaim(
                    NoEconomicClaimReason::NoProvenBilledQuantityOrApplicableCatalogQuote,
                )
            }
            (CheckId::DuplicatePolicySchedules, CoreOutcome::Waste { .. }) => {
                EconomicEffect::NoEconomicClaim(
                    NoEconomicClaimReason::NoBilledQuantityForScheduleCount,
                )
            }
            _ => EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity),
        }
    }

    fn disposition_for(check: CheckId, outcome: CoreOutcome) -> Disposition {
        match outcome {
            CoreOutcome::Waste { .. } => Disposition::Finding {
                class: FindingClass::Waste,
                reason: finding_reason_for(check),
            },
            CoreOutcome::ExclusionProtected { .. } => Disposition::Finding {
                class: FindingClass::Exclusion,
                reason: FindingReason::ProtectedResource,
            },
            CoreOutcome::BelowAgeThreshold { newest_age_days } => {
                Disposition::NoFinding(NoFindingReason::PredicateFalse {
                    observed: PredicateObserved::NewestAgeDays(newest_age_days),
                    threshold_or_counterexample: PredicateObserved::AgeThresholdDays(
                        STALE_AMI_AGE_DAYS,
                    ),
                })
            }
            CoreOutcome::DistinctScheduleValue => {
                Disposition::NoFinding(NoFindingReason::PredicateFalse {
                    observed: PredicateObserved::ScheduleValuesDistinct,
                    threshold_or_counterexample: PredicateObserved::ScheduleValuesIdentical,
                })
            }
            CoreOutcome::UniqueSchedule { occurrence_count } => {
                Disposition::NoFinding(NoFindingReason::PredicateFalse {
                    observed: PredicateObserved::DuplicateCount(occurrence_count),
                    threshold_or_counterexample: PredicateObserved::DuplicateThreshold(
                        DUPLICATE_SCHEDULE_COUNT,
                    ),
                })
            }
            CoreOutcome::IncompleteChainCoverage {
                window_end_epoch_day,
            } => Disposition::NotAssessed(NotAssessedReason::IncompleteCoverage {
                source: AMI_CHAIN_SOURCE,
                window_end_epoch_day,
            }),
            CoreOutcome::IncompletePlanCoverage {
                window_end_epoch_day,
            } => Disposition::NotAssessed(NotAssessedReason::IncompleteCoverage {
                source: PLAN_SCHEDULE_SOURCE,
                window_end_epoch_day,
            }),
            CoreOutcome::IncompleteScheduleCoverage {
                window_end_epoch_day,
            } => Disposition::NotAssessed(NotAssessedReason::IncompleteCoverage {
                source: PLAN_SCHEDULE_SOURCE,
                window_end_epoch_day,
            }),
            CoreOutcome::MissingChainWindowStart => Disposition::NotAssessed(
                NotAssessedReason::MissingEvidence(MissingField::ChainWindowStart),
            ),
            CoreOutcome::MissingChainWindowEnd => Disposition::NotAssessed(
                NotAssessedReason::MissingEvidence(MissingField::ChainWindowEnd),
            ),
            CoreOutcome::MissingChainCompleteness => Disposition::NotAssessed(
                NotAssessedReason::MissingEvidence(MissingField::ChainCompleteness),
            ),
            CoreOutcome::MissingChainEntries => Disposition::NotAssessed(
                NotAssessedReason::MissingEvidence(MissingField::ChainEntries),
            ),
            CoreOutcome::MissingNewestSnapshot => Disposition::NotAssessed(
                NotAssessedReason::MissingEvidence(MissingField::NewestSnapshot),
            ),
            CoreOutcome::MissingAmiCreationDate => Disposition::NotAssessed(
                NotAssessedReason::MissingEvidence(MissingField::AmiCreationDate),
            ),
            CoreOutcome::MissingLaunchTemplateReferences => Disposition::NotAssessed(
                NotAssessedReason::MissingEvidence(MissingField::LaunchTemplateReferences),
            ),
            CoreOutcome::LiveLaunchTemplateReference => {
                Disposition::NoFinding(NoFindingReason::PredicateFalse {
                    observed: PredicateObserved::LiveLaunchTemplateReference,
                    threshold_or_counterexample: PredicateObserved::LiveLaunchTemplateReference,
                })
            }
            CoreOutcome::BelowAmiAgeThreshold { ami_age_days } => {
                Disposition::NoFinding(NoFindingReason::PredicateFalse {
                    observed: PredicateObserved::NewestAmiAgeDays(ami_age_days),
                    threshold_or_counterexample: PredicateObserved::AgeThresholdDays(
                        STALE_AMI_AGE_DAYS,
                    ),
                })
            }
            CoreOutcome::MissingBackupPlanWindowEnd => Disposition::NotAssessed(
                NotAssessedReason::MissingEvidence(MissingField::BackupPlanWindowEnd),
            ),
            CoreOutcome::MissingBackupPlanEntries => Disposition::NotAssessed(
                NotAssessedReason::MissingEvidence(MissingField::BackupPlanEntries),
            ),
            CoreOutcome::MissingBackupPlanSchedules => Disposition::NotAssessed(
                NotAssessedReason::MissingEvidence(MissingField::BackupPlanScheduleSet),
            ),
            CoreOutcome::MissingPlanWindowStart => Disposition::NotAssessed(
                NotAssessedReason::MissingEvidence(MissingField::PlanWindowStart),
            ),
            CoreOutcome::MissingSchedulePairs => Disposition::NotAssessed(
                NotAssessedReason::MissingEvidence(MissingField::SchedulePairs),
            ),
            CoreOutcome::MissingProtectionState => Disposition::NotAssessed(
                NotAssessedReason::MissingEvidence(MissingField::ProtectionState),
            ),
            CoreOutcome::InvalidObservation {
                newest_epoch_day,
                lookback_epoch_day,
            } => Disposition::NotAssessed(NotAssessedReason::InvalidObservation {
                newest_epoch_day,
                lookback_epoch_day,
            }),
            CoreOutcome::ArithmeticOverflow => {
                Disposition::NotAssessed(NotAssessedReason::ArithmeticOverflow)
            }
        }
    }

    fn snapshot_summary(ev: &Wbackup03Evidence) -> (bool, Option<i64>) {
        if matches!(ev.chain_nonempty, Observed::Known(false)) {
            return (false, None);
        }
        if !matches!(ev.chain_complete, Observed::Known(true)) {
            return (false, None);
        }
        (
            matches!(ev.newest_snapshot_epoch_day, Observed::Known(_)),
            age_days_i64(ev.newest_snapshot_epoch_day, ev.window_end_epoch_day),
        )
    }

    fn evidence_summary_for(
        check: CheckId,
        ev: &Wbackup03Evidence,
        eligible: bool,
        schedule_count: Observed<i64>,
    ) -> EvidenceSummary {
        let (newest_snapshot_present, newest_age_days, occurrence_count) = if !eligible {
            (false, None, None)
        } else {
            match check {
                CheckId::StaleAmiBackingChain => {
                    let (present, age) = snapshot_summary(ev);
                    (present, age, None)
                }
                CheckId::DuplicatePolicySchedules => {
                    let scopes_complete = matches!(ev.entries_complete, Observed::Known(true))
                        && matches!(ev.schedules_complete, Observed::Known(true))
                        && matches!(
                            (ev.window_start_epoch_day, ev.window_end_epoch_day),
                            (Observed::Known(start), Observed::Known(end))
                                if start <= end
                            && matches!(
                                i128::from(end).checked_sub(i128::from(start)),
                                Some(days)
                                    if days >= i128::from(DUPLICATE_SCHEDULE_LOOKBACK_DAYS)
                            )
                        );
                    (
                        false,
                        None,
                        if scopes_complete {
                            match schedule_count {
                                Observed::Known(n) if n >= 0 => Some(n),
                                Observed::Known(_) | Observed::Missing | Observed::Partial => None,
                            }
                        } else {
                            None
                        },
                    )
                }
            }
        };
        EvidenceSummary {
            subject_id: ev.subject_id.clone(),
            newest_snapshot_present,
            newest_age_days,
            occurrence_count,
        }
    }

    fn age_days_i64(day: Observed<i64>, window_end: Observed<i64>) -> Option<i64> {
        match (day, window_end) {
            (Observed::Known(known_day), Observed::Known(w)) => {
                let age = i128::from(w).checked_sub(i128::from(known_day))?;
                if age >= 0 && age <= i128::from(i64::MAX) {
                    i64::try_from(age).ok()
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    #[must_use]
    pub fn classify(check: CheckId, ev: &Wbackup03Evidence) -> CheckResult {
        let eligible = policy_for(check).is_some_and(|policy| ev.kind == policy.eligible_kind);
        if !eligible {
            return CheckResult {
                id: check,
                disposition: Disposition::NoFinding(NoFindingReason::NotEligible),
                evidence: evidence_summary_for(check, ev, false, Observed::Missing),
                economic_effect: EconomicEffect::NoEconomicClaim(
                    NoEconomicClaimReason::NoVerifiedOpportunity,
                ),
                remediation: None,
            };
        }
        let mut schedule_count = Observed::Missing;
        let outcome = match check {
            CheckId::StaleAmiBackingChain => classify_stale_ami_chain(
                ev.newest_snapshot_epoch_day,
                match &ev.ami_creation_epoch_days {
                    Observed::Known(days) => newest_epoch_day(days),
                    Observed::Missing | Observed::Partial => Observed::Missing,
                },
                ev.live_launch_template_reference,
                (ev.window_start_epoch_day, ev.window_end_epoch_day),
                ev.chain_complete,
                ev.chain_nonempty,
                ev.protection,
            ),
            CheckId::DuplicatePolicySchedules => {
                let (schedule_value, occurrence_count) =
                    schedule_pair_identity::derive(&ev.schedule_pairs);
                schedule_count = occurrence_count;
                classify_duplicate_schedules(
                    ev.window_start_epoch_day,
                    ev.window_end_epoch_day,
                    ev.entries_complete,
                    ev.schedules_complete,
                    schedule_value,
                    occurrence_count,
                    ev.protection,
                )
            }
        };
        CheckResult {
            id: check,
            disposition: disposition_for(check, outcome),
            evidence: evidence_summary_for(check, ev, eligible, schedule_count),
            economic_effect: effect_for(check, &outcome),
            remediation: remediation_for(check, &outcome),
        }
    }

    #[must_use]
    pub fn evaluate_wbackup03(ev: &Wbackup03Evidence) -> CheckResult {
        let check = match ev.kind {
            ResourceKind::AmiBackingChain => CheckId::StaleAmiBackingChain,
            ResourceKind::BackupPlan => CheckId::DuplicatePolicySchedules,
        };
        classify(check, ev)
    }

    #[must_use]
    pub fn evaluate_pack(evidences: &[Wbackup03Evidence]) -> Vec<CheckResult> {
        enum Observation<'a> {
            Original(&'a Wbackup03Evidence),
            Conflicting,
        }

        crate::waste::bindings::fold_bindings(
            evidences,
            |evidence| {
                (
                    evidence.subject_id.as_str(),
                    match evidence.kind {
                        ResourceKind::AmiBackingChain => 0u8,
                        ResourceKind::BackupPlan => 1u8,
                    },
                )
            },
            |evidence| {
                (
                    evaluate_wbackup03(evidence),
                    Observation::Original(evidence),
                )
            },
            |existing, state, next| {
                let Observation::Original(observed) = &*state else {
                    return;
                };
                if *observed == next {
                    return;
                }
                *state = Observation::Conflicting;
                existing.disposition =
                    Disposition::NotAssessed(NotAssessedReason::ConflictingEvidence);
                existing.evidence.newest_snapshot_present = false;
                existing.evidence.newest_age_days = None;
                existing.evidence.occurrence_count = None;
                existing.economic_effect =
                    EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity);
                existing.remediation = None;
            },
        )
    }
}

#[cfg(not(inventory_verus))]
pub use native::*;
