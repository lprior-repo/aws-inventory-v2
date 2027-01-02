#[cfg(inventory_verus)]
use vstd::prelude::*;
#[path = "wcontainers02/flux_core.rs"]
mod flux_core;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    LowRequestedMemory,
    UnscheduledReservedCapacity,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceKind {
    EcsTaskDefinition,
    EcsService,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Observed {
    Known(i128),
    Missing,
    Partial,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TaskDefinitionFamily {
    pub bytes: [u8; 255],
    pub length: u16,
}

#[cfg(inventory_verus)]
verus! {
    impl TaskDefinitionFamily {
        pub fn from_single_ascii(byte: u8) -> (result: Option<Self>)
            ensures result.is_some() == (byte > 0 && byte <= 127)
        {
            if byte == 0 || byte > 127 {
                None
            } else {
                let mut bytes = [0u8; 255];
                bytes[0] = byte;
                Some(TaskDefinitionFamily { bytes, length: 1 })
            }
        }
    }
}

#[cfg(not(inventory_verus))]
impl TaskDefinitionFamily {
    #[must_use]
    pub fn new(name: &str) -> Option<Self> {
        let bytes = name.as_bytes();
        if bytes.is_empty() || bytes.len() > 255 || !bytes.is_ascii() {
            return None;
        }
        let mut family = [0; 255];
        for (target, source) in family.iter_mut().zip(bytes.iter()) {
            *target = *source;
        }
        Some(Self {
            bytes: family,
            length: u16::try_from(bytes.len()).ok()?,
        })
    }

    #[must_use]
    pub fn from_single_ascii(byte: u8) -> Option<Self> {
        if byte == 0 || byte > 127 {
            return None;
        }
        let mut bytes = [0; 255];
        bytes[0] = byte;
        Some(Self { bytes, length: 1 })
    }

    pub(crate) fn as_bytes(&self) -> &[u8] {
        match self.bytes.get(..usize::from(self.length)) {
            Some(bytes) => bytes,
            None => &[],
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ObservedFamilyState {
    Known,
    Missing,
    Partial,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObservedFamily {
    state: ObservedFamilyState,
    family: TaskDefinitionFamily,
}

#[cfg(inventory_verus)]
verus! {
    impl ObservedFamily {
        pub closed spec fn known_spec(family: TaskDefinitionFamily) -> Self {
            ObservedFamily { state: ObservedFamilyState::Known, family }
        }

        #[cfg_attr(inventory_verus, verifier::when_used_as_spec(known_spec))]
        pub fn known(family: TaskDefinitionFamily) -> (result: Self)
            ensures
                result == Self::known_spec(family),
                Self::is_known(result),
                Self::known_family(result) == family,
        {
            ObservedFamily { state: ObservedFamilyState::Known, family }
        }

        pub closed spec fn is_known(this: Self) -> bool {
            this.state == ObservedFamilyState::Known
        }

        pub closed spec fn known_family(this: Self) -> TaskDefinitionFamily {
            this.family
        }

        pub closed spec fn is_missing(this: Self) -> bool {
            this.state == ObservedFamilyState::Missing
        }

        pub fn missing() -> (result: Self)
            ensures Self::is_missing(result), !Self::is_known(result)
        {
            let mut bytes = [0u8; 255];
            bytes[0] = 0;
            ObservedFamily {
                state: ObservedFamilyState::Missing,
                family: TaskDefinitionFamily { bytes, length: 0 },
            }
        }

        pub closed spec fn is_partial(this: Self) -> bool {
            this.state == ObservedFamilyState::Partial
        }

        pub fn partial() -> (result: Self)
            ensures Self::is_partial(result), !Self::is_known(result)
        {
            let mut bytes = [0u8; 255];
            bytes[0] = 0;
            ObservedFamily {
                state: ObservedFamilyState::Partial,
                family: TaskDefinitionFamily { bytes, length: 0 },
            }
        }
    }
}

#[cfg(not(inventory_verus))]
impl ObservedFamily {
    #[must_use]
    pub fn known(family: TaskDefinitionFamily) -> Self {
        Self {
            state: ObservedFamilyState::Known,
            family,
        }
    }

    #[must_use]
    pub fn missing() -> Self {
        Self {
            state: ObservedFamilyState::Missing,
            family: TaskDefinitionFamily {
                bytes: [0u8; 255],
                length: 0,
            },
        }
    }

    #[must_use]
    pub fn partial() -> Self {
        Self {
            state: ObservedFamilyState::Partial,
            family: TaskDefinitionFamily {
                bytes: [0u8; 255],
                length: 0,
            },
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CleanupSafety {
    Clear,
    ProtectionEnabled,
    RetentionActive,
    Unknown,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContainerEvidence {
    pub kind: ResourceKind,
    pub requested_mib: Observed,
    pub p95_used_mib: Observed,
    pub task_definition_revision: Observed,
    pub task_definition_family: ObservedFamily,
    pub active_task_definition_revision: Observed,
    pub active_task_definition_family: ObservedFamily,
    pub metric_task_definition_revision: Observed,
    pub metric_task_definition_family: ObservedFamily,
    pub memory_window_task_definition_revision: Observed,
    pub memory_window_task_definition_family: ObservedFamily,
    pub memory_window_start_day: Observed,
    pub memory_window_end_day: Observed,
    pub memory_window_sample_count: Observed,
    pub memory_window_required_sample_count: Observed,
    pub memory_window_covered_day_count: Observed,
    pub p95_sample_count: Observed,
    pub p95_required_sample_count: Observed,
    pub p95_covered_day_count: Observed,
    pub p95_window_start_day: Observed,
    pub p95_window_end_day: Observed,
    pub memory_window_complete: bool,
    pub reserved_units: Observed,
    pub assigned_tasks: Observed,
    pub schedule_window_start_day: Observed,
    pub schedule_window_end_day: Observed,
    pub schedule_window_covered_day_count: Observed,
    pub task_history_start_day: Observed,
    pub task_history_end_day: Observed,
    pub task_history_covered_day_count: Observed,
    pub standby: bool,
    pub cleanup_safety: CleanupSafety,
    pub memory_rate_per_mib_month: Option<i128>,
    pub reserved_unit_rate_per_month: Option<i128>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    MissingRequestedMemory,
    MissingP95Usage,
    MissingTaskDefinitionRevision,
    MissingReservedUnits,
    MissingAssignedTaskCount,
    IncompleteWindow,
    InvalidQuantity,
    InvalidRate,
    MissingUnitRate,
    MissingCleanupSafety,
    ArithmeticOverflow,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExclusionReason {
    Standby,
    ProtectionEnabled,
    RetentionPolicyActive,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Priced { monthly_savings: i128 },
    BelowThreshold { delta: i128 },
    Excluded { reason: ExclusionReason },
    NotAssessed(NotAssessedReason),
    NotEligible,
}

#[cfg(inventory_verus)]
verus! {


    spec fn memory_inputs_match(ev: ContainerEvidence, requested: i128, p95: i128, revision: i128) -> bool {
        requested >= 0 && p95 >= 0
            && ev.requested_mib == Observed::Known(requested)
            && ev.p95_used_mib == Observed::Known(p95)
            && ev.task_definition_revision == Observed::Known(revision)
            && ev.active_task_definition_revision == Observed::Known(revision)
            && ev.metric_task_definition_revision == Observed::Known(revision)
            && ev.memory_window_task_definition_revision == Observed::Known(revision)
    }

    pub open spec fn p95_within_25pct(p95: int, requested: int) -> bool {
        p95 * 4 <= requested
    }



    pub open spec fn task_families_match(
        requested: TaskDefinitionFamily,
        candidate: TaskDefinitionFamily,
    ) -> bool {
        requested.length == candidate.length && requested.bytes@ =~= candidate.bytes@
    }



    pub open spec fn observed_families_match(
        requested: ObservedFamily,
        active: ObservedFamily,
        metric: ObservedFamily,
        window: ObservedFamily,
    ) -> bool {
        ObservedFamily::is_known(requested)
            && ObservedFamily::is_known(active)
            && ObservedFamily::is_known(metric)
            && ObservedFamily::is_known(window)
            && task_families_match(
                ObservedFamily::known_family(requested),
                ObservedFamily::known_family(active),
            )
            && task_families_match(
                ObservedFamily::known_family(requested),
                ObservedFamily::known_family(metric),
            )
            && task_families_match(
                ObservedFamily::known_family(requested),
                ObservedFamily::known_family(window),
            )
    }


    pub open spec fn complete_memory_coverage(
        observed: Observed,
        required: Observed,
        covered_days: Observed,
        start: Observed,
        end: Observed,
    ) -> bool {
        match (observed, required, covered_days, start, end) {
            (
                Observed::Known(count),
                Observed::Known(expected),
                Observed::Known(days),
                Observed::Known(start_day),
                Observed::Known(end_day),
            ) => count >= expected
                && expected == end_day - start_day
                && days == end_day - start_day
                && expected >= 30,
            _ => false,
        }
    }

    pub open spec fn complete_p95_coverage(
        observed: Observed,
        required: Observed,
        covered_days: Observed,
        start: Observed,
        end: Observed,
    ) -> bool {
        complete_memory_coverage(observed, required, covered_days, start, end)
    }


    pub open spec fn observed_equal(left: Observed, right: Observed) -> bool {
        match (left, right) {
            (Observed::Known(left_value), Observed::Known(right_value)) => left_value == right_value,
            (Observed::Missing, Observed::Missing) => true,
            (Observed::Partial, Observed::Partial) => true,
            _ => false,
        }
    }

    pub open spec fn windows_match(
        memory_start: Observed,
        memory_end: Observed,
        p95_start: Observed,
        p95_end: Observed,
    ) -> bool {
        observed_equal(p95_start, memory_start) && observed_equal(p95_end, memory_end)
    }


    pub open spec fn complete_memory_window(start: Observed, end: Observed) -> bool {
        match (start, end) {
            (Observed::Known(start_day), Observed::Known(end_day)) =>
                start_day >= 0 && end_day >= start_day && end_day - start_day >= 30,
            _ => false,
        }
    }


    pub open spec fn mem_classification_model(ev: ContainerEvidence) -> Classification {
        match ev.requested_mib {
            Observed::Missing => Classification::NotAssessed(NotAssessedReason::MissingRequestedMemory),
            Observed::Partial => Classification::NotAssessed(NotAssessedReason::IncompleteWindow),
            Observed::Known(requested) => {
                if requested < 0 {
                    Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                } else {
                    match ev.p95_used_mib {
                        Observed::Missing => Classification::NotAssessed(NotAssessedReason::MissingP95Usage),
                        Observed::Partial => Classification::NotAssessed(NotAssessedReason::IncompleteWindow),
                        Observed::Known(p95) => {
                            if p95 < 0 {
                                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                            } else {
                                match ev.task_definition_revision {
                                    Observed::Missing => Classification::NotAssessed(NotAssessedReason::MissingTaskDefinitionRevision),
                                    Observed::Partial => Classification::NotAssessed(NotAssessedReason::IncompleteWindow),
                                    Observed::Known(requested_revision) => {
                                        let family_matches = observed_families_match(
                                            ev.task_definition_family,
                                            ev.active_task_definition_family,
                                            ev.metric_task_definition_family,
                                            ev.memory_window_task_definition_family,
                                        );
                                        if !family_matches
                                            || ev.active_task_definition_revision != Observed::Known(requested_revision)
                                            || ev.metric_task_definition_revision != Observed::Known(requested_revision)
                                            || ev.memory_window_task_definition_revision != Observed::Known(requested_revision) {
                                            Classification::NotAssessed(NotAssessedReason::IncompleteWindow)
                                        } else if !ev.memory_window_complete
                                            || !complete_memory_window(ev.memory_window_start_day, ev.memory_window_end_day)
                                            || !complete_memory_coverage(ev.memory_window_sample_count, ev.memory_window_required_sample_count, ev.memory_window_covered_day_count, ev.memory_window_start_day, ev.memory_window_end_day)
                                            || !complete_p95_coverage(ev.p95_sample_count, ev.p95_required_sample_count, ev.p95_covered_day_count, ev.p95_window_start_day, ev.p95_window_end_day)
                                            || !windows_match(
                                                ev.memory_window_start_day,
                                                ev.memory_window_end_day,
                                                ev.p95_window_start_day,
                                                ev.p95_window_end_day,
                                            ) {
                                            Classification::NotAssessed(NotAssessedReason::IncompleteWindow)
                                        } else if !flux_core::checked_sub_fits(requested, p95) {
                                            Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
                                        } else if !flux_core::checked_mul_fits(p95, 4) {
                                            Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
                                        } else {
                                            let delta = requested as int - p95 as int;
                                            if !(p95 as int * 4 <= requested as int) || delta <= 0 {
                                                Classification::BelowThreshold { delta: delta as i128 }
                                            } else {
                                                match ev.memory_rate_per_mib_month {
                                                    None => Classification::NotAssessed(NotAssessedReason::MissingUnitRate),
                                                    Some(rate) => {
                                                        if rate < 0 {
                                                            Classification::NotAssessed(NotAssessedReason::InvalidRate)
                                                        } else if !flux_core::checked_mul_fits(delta as i128, rate) {
                                                            Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
                                                        } else {
                                                            Classification::Priced { monthly_savings: (delta * rate as int) as i128 }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    pub open spec fn reservation_window_complete(start: Observed, end: Observed, covered_days: Observed) -> bool {
        match (start, end, covered_days) {
            (Observed::Known(start_day), Observed::Known(end_day), Observed::Known(days)) =>
                start_day >= 0 && end_day - start_day >= 30
                    && days == end_day - start_day,
            _ => false,
        }
    }

    pub open spec fn reservation_windows_match_fields(
        schedule_start: Observed,
        schedule_end: Observed,
        schedule_covered: Observed,
        history_start: Observed,
        history_end: Observed,
        history_covered: Observed,
    ) -> bool {
        reservation_window_complete(schedule_start, schedule_end, schedule_covered)
            && reservation_window_complete(history_start, history_end, history_covered)
            && schedule_start == history_start
            && schedule_end == history_end
    }

    pub open spec fn reservation_windows_match(ev: ContainerEvidence) -> bool {
        reservation_windows_match_fields(
            ev.schedule_window_start_day,
            ev.schedule_window_end_day,
            ev.schedule_window_covered_day_count,
            ev.task_history_start_day,
            ev.task_history_end_day,
            ev.task_history_covered_day_count,
        )
    }

    pub open spec fn res_classification_model(ev: ContainerEvidence) -> Classification {
        match ev.reserved_units {
            Observed::Missing => Classification::NotAssessed(NotAssessedReason::MissingReservedUnits),
            Observed::Partial => Classification::NotAssessed(NotAssessedReason::IncompleteWindow),
            Observed::Known(units) => {
                if units < 0 {
                    Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                } else {
                    match ev.assigned_tasks {
                        Observed::Missing => Classification::NotAssessed(NotAssessedReason::MissingAssignedTaskCount),
                        Observed::Partial => Classification::NotAssessed(NotAssessedReason::IncompleteWindow),
                        Observed::Known(assigned) => {
                            if assigned < 0 {
                                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                            } else if !reservation_windows_match(ev)
                            {
                                Classification::NotAssessed(NotAssessedReason::IncompleteWindow)
                            } else if ev.standby {
                                Classification::Excluded { reason: ExclusionReason::Standby }
                            } else {
                                match ev.cleanup_safety {
                                    CleanupSafety::Clear => {
                                        if flux_core::reservation_threshold_spec(units, assigned) {
                                            match ev.reserved_unit_rate_per_month {
                                                None => Classification::NotAssessed(NotAssessedReason::MissingUnitRate),
                                                Some(rate) => {
                                                    if rate < 0 {
                                                        Classification::NotAssessed(NotAssessedReason::InvalidRate)
                                                    } else if !flux_core::checked_mul_fits(units, rate) {
                                                        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
                                                    } else {
                                                        Classification::Priced { monthly_savings: (units as int * rate as int) as i128 }
                                                    }
                                                }
                                            }
                                        } else {
                                            Classification::BelowThreshold { delta: assigned }
                                        }
                                    }
                                    CleanupSafety::ProtectionEnabled => Classification::Excluded { reason: ExclusionReason::ProtectionEnabled },
                                    CleanupSafety::RetentionActive => Classification::Excluded { reason: ExclusionReason::RetentionPolicyActive},
                                    CleanupSafety::Unknown => Classification::NotAssessed(NotAssessedReason::MissingCleanupSafety),
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    pub open spec fn classification_model(check: CheckId, ev: ContainerEvidence) -> Classification {
        match check {
            CheckId::LowRequestedMemory => {
                if ev.kind != ResourceKind::EcsTaskDefinition {
                    Classification::NotEligible
                } else {
                    mem_classification_model(ev)
                }
            }
            CheckId::UnscheduledReservedCapacity => {
                if ev.kind != ResourceKind::EcsService {
                    Classification::NotEligible
                } else {
                    res_classification_model(ev)
                }
            }
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == task_families_match(*requested, *candidate)))]
fn task_families_match_exec(
    requested: &TaskDefinitionFamily,
    candidate: &TaskDefinitionFamily,
) -> bool {
    #[cfg(inventory_verus)]
    let bytes_equal = {
        let mut bytes_equal = true;
        let mut index: usize = 0;
        verus_exec_expr! {
            while index < requested.bytes.len()
                invariant index <= 255,
                    bytes_equal == (forall|i: int| 0 <= i < index as int
                        ==> requested.bytes@[i] == candidate.bytes@[i]),
                decreases requested.bytes.len() - index,
            {
                bytes_equal = bytes_equal && requested.bytes[index] == candidate.bytes[index];
                index += 1;
            }
        }
        bytes_equal
    };
    #[cfg(not(inventory_verus))]
    let bytes_equal = requested
        .bytes
        .iter()
        .zip(candidate.bytes.iter())
        .all(|(left, right)| left == right);
    #[cfg(inventory_verus)]
    proof! {
        assert(bytes_equal == (requested.bytes@ =~= candidate.bytes@));
        reveal(task_families_match);
        assert((requested.length == candidate.length && bytes_equal)
            == task_families_match(*requested, *candidate));
    }
    requested.length == candidate.length && bytes_equal
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == observed_equal(*left, *right)))]
fn observed_equal_exec(left: &Observed, right: &Observed) -> bool {
    match (*left, *right) {
        (Observed::Known(left_value), Observed::Known(right_value)) => left_value == right_value,
        (Observed::Missing, Observed::Missing) => true,
        (Observed::Partial, Observed::Partial) => true,
        _ => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == observed_families_match(
    ev.task_definition_family,
    ev.active_task_definition_family,
    ev.metric_task_definition_family,
    ev.memory_window_task_definition_family,
)))]
fn observed_families_complete(ev: &ContainerEvidence) -> bool {
    observed_families_match_exec(
        &ev.task_definition_family,
        &ev.active_task_definition_family,
        &ev.metric_task_definition_family,
        &ev.memory_window_task_definition_family,
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == observed_families_match(*requested, *active, *metric, *window)))]
fn observed_families_match_exec(
    requested: &ObservedFamily,
    active: &ObservedFamily,
    metric: &ObservedFamily,
    window: &ObservedFamily,
) -> bool {
    let result = match (requested, active, metric, window) {
        (
            ObservedFamily {
                state: ObservedFamilyState::Known,
                family: inner_requested,
            },
            ObservedFamily {
                state: ObservedFamilyState::Known,
                family: inner_active,
            },
            ObservedFamily {
                state: ObservedFamilyState::Known,
                family: inner_metric,
            },
            ObservedFamily {
                state: ObservedFamilyState::Known,
                family: inner_window,
            },
        ) => {
            task_families_match_exec(inner_requested, inner_active)
                && task_families_match_exec(inner_requested, inner_metric)
                && task_families_match_exec(inner_requested, inner_window)
        }
        _ => false,
    };
    #[cfg(inventory_verus)]
    proof! {
        reveal(observed_families_match);
        reveal(task_families_match);
        assert(result == observed_families_match(*requested, *active, *metric, *window));
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == windows_match(*memory_start, *memory_end, *p95_start, *p95_end)))]
fn memory_and_p95_windows_match(
    memory_start: &Observed,
    memory_end: &Observed,
    p95_start: &Observed,
    p95_end: &Observed,
) -> bool {
    let result =
        observed_equal_exec(p95_start, memory_start) && observed_equal_exec(p95_end, memory_end);
    #[cfg(inventory_verus)]
    proof! {
        reveal(windows_match);
        reveal(observed_equal);
        assert(result == windows_match(*memory_start, *memory_end, *p95_start, *p95_end));
    }
    result
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CheckSpec {
    pub id: CheckId,
    pub stable_id: &'static str,
    pub eligible_kind: ResourceKind,
    pub aws_source: &'static str,
    pub units: &'static str,
    pub signal: &'static str,
    pub threshold: &'static str,
    pub lookback: &'static str,
    pub exclusions: &'static str,
    pub remediation: &'static str,
}

#[cfg(not(inventory_verus))]
pub const CHECKS: [CheckSpec; 2] = [
    CheckSpec {
        id: CheckId::LowRequestedMemory,
        stable_id: "containers.low_requested_memory",
        eligible_kind: ResourceKind::EcsTaskDefinition,
        aws_source: "ECS task definition revision and CloudWatch Container Insights p95 memory metric",
        units: "MiB request/usage; resolved USD per MiB-month rate",
        signal: "p95 memory usage <= 25% of request over a complete window",
        threshold: "p95 * 4 <= request; request - p95 > 0",
        lookback: "30 consecutive days for the same active task-definition revision",
        exclusions: "other kinds, missing/partial revision or p95, incomplete window, invalid quantity",
        remediation: "right-size the task definition memory request after workload review",
    },
    CheckSpec {
        id: CheckId::UnscheduledReservedCapacity,
        stable_id: "containers.unscheduled_reserved_capacity",
        eligible_kind: ResourceKind::EcsService,
        aws_source: "ECS service reservations plus task placement/scheduling history",
        units: "reserved task-capacity units; resolved USD per unit-month rate",
        signal: "positive reserved units and zero assigned tasks over complete schedule and task history with cleanup safety observed",
        threshold: "reserved units > 0; assigned tasks = 0",
        lookback: "30 consecutive days of complete, matching service scheduling and task-history windows",
        exclusions: "other kinds, missing counts, incomplete window, standby, protection-enabled or retention-held reservations; unknown cleanup safety",
        remediation: "review planned workloads before releasing unused reservation capacity",
    },
];

#[cfg(not(inventory_verus))]
labels! { CheckId(&self)
    LowRequestedMemory => "containers.low_requested_memory",
    UnscheduledReservedCapacity => "containers.unscheduled_reserved_capacity",
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classification_model(check, ev),
    check == CheckId::LowRequestedMemory && ev.kind == ResourceKind::EcsTaskDefinition
        ==> result == mem_classification_model(ev),
    check == CheckId::UnscheduledReservedCapacity && ev.kind == ResourceKind::EcsService
        ==> result == res_classification_model(ev),
))]
#[must_use]
pub fn classify(check: CheckId, ev: ContainerEvidence) -> Classification {
    match (check, ev.kind) {
        (CheckId::LowRequestedMemory, ResourceKind::EcsTaskDefinition) => {
            let result = mem_classify(&ev);
            #[cfg(inventory_verus)]
            proof! {
                assert(ev.kind == ResourceKind::EcsTaskDefinition);
                reveal(classification_model);
                reveal(mem_classification_model);
                assert(classification_model(check, ev) == mem_classification_model(ev));
            }
            result
        }
        (CheckId::LowRequestedMemory, ResourceKind::EcsService) => {
            #[cfg(inventory_verus)]
            proof! {
                reveal(classification_model);
                assert(classification_model(check, ev) == Classification::NotEligible);
            }
            Classification::NotEligible
        }
        (CheckId::UnscheduledReservedCapacity, ResourceKind::EcsService) => {
            let result = res_classify(&ev);
            #[cfg(inventory_verus)]
            proof! {
                assert(result == res_classification_model(ev));
                assert(classification_model(check, ev) == res_classification_model(ev)) by {
                    reveal(classification_model);
                    reveal(res_classification_model);
                }
            }
            result
        }
        (CheckId::UnscheduledReservedCapacity, ResourceKind::EcsTaskDefinition) => {
            #[cfg(inventory_verus)]
            proof! {
                reveal(classification_model);
                assert(classification_model(check, ev) == Classification::NotEligible);
            }
            Classification::NotEligible
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
struct ObservedWindow<'a> {
    start: &'a Observed,
    end: &'a Observed,
    covered_days: &'a Observed,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == reservation_window_complete(*window.start, *window.end, *window.covered_days)))]
fn reservation_window_complete_exec(window: &ObservedWindow<'_>) -> bool {
    let result = match (*window.start, *window.end, *window.covered_days) {
        (Observed::Known(start_day), Observed::Known(end_day), Observed::Known(days)) => {
            match flux_core::checked_sub_i128(end_day, start_day) {
                Some(duration) => flux_core::reservation_window_coverage(start_day, duration, days),
                None => false,
            }
        }
        _ => false,
    };
    #[cfg(inventory_verus)]
    proof! {
        reveal(reservation_window_complete);
    }
    result
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == reservation_windows_match_fields(
    *schedule.start, *schedule.end, *schedule.covered_days,
    *history.start, *history.end, *history.covered_days,
)))]
fn reservation_windows_match_exec(
    schedule: &ObservedWindow<'_>,
    history: &ObservedWindow<'_>,
) -> bool {
    let result = reservation_window_complete_exec(schedule)
        && reservation_window_complete_exec(history)
        && observed_equal_exec(schedule.start, history.start)
        && observed_equal_exec(schedule.end, history.end);
    #[cfg(inventory_verus)]
    proof! {
        reveal(reservation_window_complete);
        reveal(reservation_windows_match_fields);
        assert(result == reservation_windows_match_fields(
            *schedule.start, *schedule.end, *schedule.covered_days,
            *history.start, *history.end, *history.covered_days,
        ));
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == reservation_windows_match(*ev)))]
fn reservation_windows_complete(ev: &ContainerEvidence) -> bool {
    let schedule = ObservedWindow {
        start: &ev.schedule_window_start_day,
        end: &ev.schedule_window_end_day,
        covered_days: &ev.schedule_window_covered_day_count,
    };
    let history = ObservedWindow {
        start: &ev.task_history_start_day,
        end: &ev.task_history_end_day,
        covered_days: &ev.task_history_covered_day_count,
    };
    reservation_windows_match_exec(&schedule, &history)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == complete_memory_coverage(*observed, *required, *covered_days, *start, *end)))]
fn observed_coverage_complete(
    observed: &Observed,
    required: &Observed,
    covered_days: &Observed,
    start: &Observed,
    end: &Observed,
) -> bool {
    match (*observed, *required, *covered_days, *start, *end) {
        (
            Observed::Known(count),
            Observed::Known(expected),
            Observed::Known(days_covered),
            Observed::Known(start_day),
            Observed::Known(end_day),
        ) => match flux_core::checked_sub_i128(end_day, start_day) {
            Some(days) => flux_core::memory_sample_coverage(count, expected, days_covered, days),
            None => false,
        },
        _ => false,
    }
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures result == complete_memory_window(*start, *end)))]
fn memory_window_interval_complete(start: &Observed, end: &Observed) -> bool {
    match (*start, *end) {
        (Observed::Known(start_day), Observed::Known(end_day)) => {
            flux_core::memory_interval_complete(start_day, end_day)
        }
        _ => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == mem_classification_model(*ev)))]
fn mem_classify(ev: &ContainerEvidence) -> Classification {
    let requested = match ev.requested_mib {
        Observed::Known(v) => v,
        Observed::Missing => {
            return Classification::NotAssessed(NotAssessedReason::MissingRequestedMemory);
        }
        Observed::Partial => {
            return Classification::NotAssessed(NotAssessedReason::IncompleteWindow);
        }
    };
    if !flux_core::quantity_admissible(requested) {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    let p95 = match ev.p95_used_mib {
        Observed::Known(v) => v,
        Observed::Missing => {
            return Classification::NotAssessed(NotAssessedReason::MissingP95Usage);
        }
        Observed::Partial => {
            return Classification::NotAssessed(NotAssessedReason::IncompleteWindow);
        }
    };
    if !flux_core::quantity_admissible(p95) {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    let requested_revision = match ev.task_definition_revision {
        Observed::Missing => {
            return Classification::NotAssessed(NotAssessedReason::MissingTaskDefinitionRevision);
        }
        Observed::Partial => {
            return Classification::NotAssessed(NotAssessedReason::IncompleteWindow);
        }
        Observed::Known(revision) => revision,
    };
    let (active_revision, metric_revision, window_revision) = match (
        ev.active_task_definition_revision,
        ev.metric_task_definition_revision,
        ev.memory_window_task_definition_revision,
    ) {
        (
            Observed::Known(active_revision),
            Observed::Known(metric_revision),
            Observed::Known(window_revision),
        ) => (active_revision, metric_revision, window_revision),
        _ => return Classification::NotAssessed(NotAssessedReason::IncompleteWindow),
    };
    if !flux_core::memory_revisions_match(
        requested_revision,
        active_revision,
        metric_revision,
        window_revision,
    ) {
        return Classification::NotAssessed(NotAssessedReason::IncompleteWindow);
    }
    classify_memory_window(ev, requested, p95, requested_revision)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires
        memory_inputs_match(*ev, requested, p95, requested_revision),
    ensures result == mem_classification_model(*ev)
))]
fn classify_memory_window(
    ev: &ContainerEvidence,
    requested: i128,
    p95: i128,
    requested_revision: i128,
) -> Classification {
    let family_matches = observed_families_complete(ev);
    if !family_matches {
        #[cfg(inventory_verus)]
        proof! {
            assert(!observed_families_match(
                ev.task_definition_family,
                ev.active_task_definition_family,
                ev.metric_task_definition_family,
                ev.memory_window_task_definition_family,
            ));
            reveal(mem_classification_model);
            assert(mem_classification_model(*ev)
                == Classification::NotAssessed(NotAssessedReason::IncompleteWindow));
        }
        return Classification::NotAssessed(NotAssessedReason::IncompleteWindow);
    }
    let interval_complete =
        memory_window_interval_complete(&ev.memory_window_start_day, &ev.memory_window_end_day);
    #[cfg(inventory_verus)]
    proof! {
        reveal(complete_memory_coverage);
        reveal(complete_p95_coverage);
    }
    let memory_coverage_complete = observed_coverage_complete(
        &ev.memory_window_sample_count,
        &ev.memory_window_required_sample_count,
        &ev.memory_window_covered_day_count,
        &ev.memory_window_start_day,
        &ev.memory_window_end_day,
    );
    let p95_coverage_complete = observed_coverage_complete(
        &ev.p95_sample_count,
        &ev.p95_required_sample_count,
        &ev.p95_covered_day_count,
        &ev.p95_window_start_day,
        &ev.p95_window_end_day,
    );
    if !ev.memory_window_complete || !interval_complete {
        #[cfg(inventory_verus)]
        proof! {
            assert(interval_complete == complete_memory_window(
                ev.memory_window_start_day,
                ev.memory_window_end_day,
            ));
            assert(ev.requested_mib == Observed::Known(requested));
            assert(ev.p95_used_mib == Observed::Known(p95));
            assert(ev.task_definition_revision == Observed::Known(requested_revision));
            assert(ev.active_task_definition_revision == Observed::Known(requested_revision));
            assert(ev.metric_task_definition_revision == Observed::Known(requested_revision));
            assert(ev.memory_window_task_definition_revision == Observed::Known(requested_revision));
            assert(!ev.memory_window_complete || !complete_memory_window(
                ev.memory_window_start_day,
                ev.memory_window_end_day,
            ));
            reveal(mem_classification_model);
            assert(mem_classification_model(*ev)
                == Classification::NotAssessed(NotAssessedReason::IncompleteWindow));
        }
        return Classification::NotAssessed(NotAssessedReason::IncompleteWindow);
    }
    let coverage = (memory_coverage_complete, p95_coverage_complete);
    classify_memory_coverage(ev, requested, p95, requested_revision, coverage)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires
        memory_inputs_match(*ev, requested, p95, requested_revision),
        observed_families_match(ev.task_definition_family, ev.active_task_definition_family, ev.metric_task_definition_family, ev.memory_window_task_definition_family),
        ev.memory_window_complete,
        complete_memory_window(ev.memory_window_start_day, ev.memory_window_end_day),
        coverage.0 == complete_memory_coverage(ev.memory_window_sample_count, ev.memory_window_required_sample_count, ev.memory_window_covered_day_count, ev.memory_window_start_day, ev.memory_window_end_day),
        coverage.1 == complete_p95_coverage(ev.p95_sample_count, ev.p95_required_sample_count, ev.p95_covered_day_count, ev.p95_window_start_day, ev.p95_window_end_day),
    ensures result == mem_classification_model(*ev)
))]
fn classify_memory_coverage(
    ev: &ContainerEvidence,
    requested: i128,
    p95: i128,
    requested_revision: i128,
    coverage: (bool, bool),
) -> Classification {
    let (memory_coverage_complete, p95_coverage_complete) = coverage;
    if !memory_coverage_complete {
        #[cfg(inventory_verus)]
        proof! {
            assert(memory_coverage_complete == complete_memory_coverage(
                ev.memory_window_sample_count,
                ev.memory_window_required_sample_count,
                ev.memory_window_covered_day_count,
                ev.memory_window_start_day,
                ev.memory_window_end_day,
            ));
            assert(ev.requested_mib == Observed::Known(requested));
            assert(ev.p95_used_mib == Observed::Known(p95));
            assert(ev.task_definition_revision == Observed::Known(requested_revision));
            assert(ev.active_task_definition_revision == Observed::Known(requested_revision));
            assert(ev.metric_task_definition_revision == Observed::Known(requested_revision));
            assert(ev.memory_window_task_definition_revision == Observed::Known(requested_revision));
            assert(!memory_coverage_complete);
            reveal(mem_classification_model);
            assert(mem_classification_model(*ev)
                == Classification::NotAssessed(NotAssessedReason::IncompleteWindow));
        }
        return Classification::NotAssessed(NotAssessedReason::IncompleteWindow);
    }
    if !p95_coverage_complete {
        #[cfg(inventory_verus)]
        proof! {
            assert(p95_coverage_complete == complete_p95_coverage(
                ev.p95_sample_count,
                ev.p95_required_sample_count,
                ev.p95_covered_day_count,
                ev.p95_window_start_day,
                ev.p95_window_end_day,
            ));
            assert(ev.requested_mib == Observed::Known(requested));
            assert(ev.p95_used_mib == Observed::Known(p95));
            assert(ev.task_definition_revision == Observed::Known(requested_revision));
            assert(ev.active_task_definition_revision == Observed::Known(requested_revision));
            assert(ev.metric_task_definition_revision == Observed::Known(requested_revision));
            assert(ev.memory_window_task_definition_revision == Observed::Known(requested_revision));
            assert(!p95_coverage_complete);
            reveal(mem_classification_model);
            assert(mem_classification_model(*ev)
                == Classification::NotAssessed(NotAssessedReason::IncompleteWindow));
        }
        return Classification::NotAssessed(NotAssessedReason::IncompleteWindow);
    }
    classify_matching_windows(ev, requested, p95, requested_revision)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires
        memory_inputs_match(*ev, requested, p95, requested_revision),
        observed_families_match(ev.task_definition_family, ev.active_task_definition_family, ev.metric_task_definition_family, ev.memory_window_task_definition_family),
        ev.memory_window_complete,
        complete_memory_window(ev.memory_window_start_day, ev.memory_window_end_day),
        complete_memory_coverage(ev.memory_window_sample_count, ev.memory_window_required_sample_count, ev.memory_window_covered_day_count, ev.memory_window_start_day, ev.memory_window_end_day),
        complete_p95_coverage(ev.p95_sample_count, ev.p95_required_sample_count, ev.p95_covered_day_count, ev.p95_window_start_day, ev.p95_window_end_day),
    ensures result == mem_classification_model(*ev)
))]
fn classify_matching_windows(
    ev: &ContainerEvidence,
    requested: i128,
    p95: i128,
    requested_revision: i128,
) -> Classification {
    let windows_match = memory_and_p95_windows_match(
        &ev.memory_window_start_day,
        &ev.memory_window_end_day,
        &ev.p95_window_start_day,
        &ev.p95_window_end_day,
    );
    if !windows_match {
        #[cfg(inventory_verus)]
        proof! {
            assert(ev.requested_mib == Observed::Known(requested));
            assert(ev.p95_used_mib == Observed::Known(p95));
            assert(ev.task_definition_revision == Observed::Known(requested_revision));
            assert(ev.active_task_definition_revision == Observed::Known(requested_revision));
            assert(ev.metric_task_definition_revision == Observed::Known(requested_revision));
            assert(ev.memory_window_task_definition_revision == Observed::Known(requested_revision));
            assert(ev.p95_window_start_day != ev.memory_window_start_day
                || ev.p95_window_end_day != ev.memory_window_end_day);
            reveal(mem_classification_model);
            assert(mem_classification_model(*ev)
                == Classification::NotAssessed(NotAssessedReason::IncompleteWindow));
        }
        return Classification::NotAssessed(NotAssessedReason::IncompleteWindow);
    }
    classify_memory_savings(ev, requested, p95, requested_revision)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires
        memory_inputs_match(*ev, requested, p95, _requested_revision),
        observed_families_match(ev.task_definition_family, ev.active_task_definition_family, ev.metric_task_definition_family, ev.memory_window_task_definition_family),
        ev.memory_window_complete,
        complete_memory_window(ev.memory_window_start_day, ev.memory_window_end_day),
        complete_memory_coverage(ev.memory_window_sample_count, ev.memory_window_required_sample_count, ev.memory_window_covered_day_count, ev.memory_window_start_day, ev.memory_window_end_day),
        complete_p95_coverage(ev.p95_sample_count, ev.p95_required_sample_count, ev.p95_covered_day_count, ev.p95_window_start_day, ev.p95_window_end_day),
        windows_match(ev.memory_window_start_day, ev.memory_window_end_day, ev.p95_window_start_day, ev.p95_window_end_day),
    ensures result == mem_classification_model(*ev)
))]
fn classify_memory_savings(
    ev: &ContainerEvidence,
    requested: i128,
    p95: i128,
    _requested_revision: i128,
) -> Classification {
    let delta = match flux_core::checked_sub_i128(requested, p95) {
        Some(d) => d,
        None => {
            #[cfg(inventory_verus)]
            proof! {
                assert(requested >= 0);
                assert(p95 >= 0);
                assert(requested as int - p95 as int >= -(i128::MAX as int));
                assert(requested as int - p95 as int <= i128::MAX as int);
                assert(i128::MIN as int <= -(i128::MAX as int));
                assert(flux_core::checked_sub_fits(requested, p95)) by {
                    assert(i128::MIN as int <= requested as int - p95 as int);
                    assert(requested as int - p95 as int <= i128::MAX as int);
                }
            }
            return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow);
        }
    };
    let scaled = match flux_core::checked_mul_i128(p95, 4) {
        Some(s) => s,
        None => {
            #[cfg(inventory_verus)]
            proof! {
                assert(ev.requested_mib == Observed::Known(requested));
                assert(ev.p95_used_mib == Observed::Known(p95));
                assert(ev.task_definition_revision == Observed::Known(_requested_revision));
                assert(ev.active_task_definition_revision == Observed::Known(_requested_revision));
                assert(ev.metric_task_definition_revision == Observed::Known(_requested_revision));
                assert(ev.memory_window_task_definition_revision == Observed::Known(_requested_revision));
                assert(ev.memory_window_complete);
                assert(!flux_core::checked_mul_fits(p95, 4));
                reveal(mem_classification_model);
                assert(mem_classification_model(*ev)
                    == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow));
            }
            return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow);
        }
    };
    if !flux_core::memory_threshold(scaled, requested, delta) {
        return Classification::BelowThreshold { delta };
    }
    match ev.memory_rate_per_mib_month {
        None => Classification::NotAssessed(NotAssessedReason::MissingUnitRate),
        Some(rate) => {
            if !flux_core::rate_admissible(rate) {
                return Classification::NotAssessed(NotAssessedReason::InvalidRate);
            }
            let price = flux_core::price_nonnegative(delta, rate);
            match price {
                Some(monthly_savings) => Classification::Priced { monthly_savings },
                None => {
                    #[cfg(inventory_verus)]
                    proof! {
                        assert(!flux_core::checked_mul_fits(delta, rate));
                        reveal(mem_classification_model);
                        assert(mem_classification_model(*ev)
                            == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow));
                    }
                    Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
                }
            }
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == res_classification_model(*ev)))]
fn res_classify(ev: &ContainerEvidence) -> Classification {
    use Classification::NotAssessed;
    use NotAssessedReason as Reason;
    let units = match ev.reserved_units {
        Observed::Missing => {
            return NotAssessed(Reason::MissingReservedUnits);
        }
        Observed::Partial => {
            return NotAssessed(Reason::IncompleteWindow);
        }
        Observed::Known(units) => units,
    };
    if !flux_core::quantity_admissible(units) {
        return NotAssessed(Reason::InvalidQuantity);
    }
    let assigned = match ev.assigned_tasks {
        Observed::Missing => {
            return NotAssessed(Reason::MissingAssignedTaskCount);
        }
        Observed::Partial => {
            return NotAssessed(Reason::IncompleteWindow);
        }
        Observed::Known(assigned) => assigned,
    };
    if !flux_core::quantity_admissible(assigned) {
        return NotAssessed(Reason::InvalidQuantity);
    }
    if !reservation_windows_complete(ev) {
        return NotAssessed(Reason::IncompleteWindow);
    }
    if ev.standby {
        return Classification::Excluded {
            reason: ExclusionReason::Standby,
        };
    }
    match ev.cleanup_safety {
        CleanupSafety::ProtectionEnabled => {
            return Classification::Excluded {
                reason: ExclusionReason::ProtectionEnabled,
            };
        }
        CleanupSafety::RetentionActive => {
            return Classification::Excluded {
                reason: ExclusionReason::RetentionPolicyActive,
            };
        }
        CleanupSafety::Unknown => {
            return NotAssessed(Reason::MissingCleanupSafety);
        }
        CleanupSafety::Clear => {}
    }
    if !flux_core::reservation_threshold(units, assigned) {
        return Classification::BelowThreshold { delta: assigned };
    }
    let rate = match ev.reserved_unit_rate_per_month {
        None => return NotAssessed(Reason::MissingUnitRate),
        Some(rate) => rate,
    };
    if !flux_core::rate_admissible(rate) {
        return NotAssessed(Reason::InvalidRate);
    }
    match flux_core::price_nonnegative(units, rate) {
        Some(savings) => Classification::Priced {
            monthly_savings: savings,
        },
        None => NotAssessed(Reason::ArithmeticOverflow),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn memory_ev(requested: i128, p95: Observed, rate: Option<i128>) -> ContainerEvidence {
        let family =
            TaskDefinitionFamily::new("fixture-family").expect("valid test task-definition family");
        ContainerEvidence {
            kind: ResourceKind::EcsTaskDefinition,
            requested_mib: Observed::Known(requested),
            p95_used_mib: p95,
            task_definition_revision: Observed::Known(7),
            task_definition_family: ObservedFamily::known(family),
            active_task_definition_revision: Observed::Known(7),
            active_task_definition_family: ObservedFamily::known(family),
            metric_task_definition_revision: Observed::Known(7),
            metric_task_definition_family: ObservedFamily::known(family),
            memory_window_task_definition_revision: Observed::Known(7),
            memory_window_task_definition_family: ObservedFamily::known(family),
            memory_window_start_day: Observed::Known(0),
            memory_window_end_day: Observed::Known(30),
            memory_window_sample_count: Observed::Known(30),
            memory_window_required_sample_count: Observed::Known(30),
            memory_window_covered_day_count: Observed::Known(30),
            p95_sample_count: Observed::Known(30),
            p95_required_sample_count: Observed::Known(30),
            p95_covered_day_count: Observed::Known(30),
            p95_window_start_day: Observed::Known(0),
            p95_window_end_day: Observed::Known(30),
            memory_window_complete: true,
            reserved_units: Observed::Missing,
            assigned_tasks: Observed::Missing,
            schedule_window_start_day: Observed::Missing,
            schedule_window_end_day: Observed::Missing,
            schedule_window_covered_day_count: Observed::Missing,
            task_history_start_day: Observed::Missing,
            task_history_end_day: Observed::Missing,
            task_history_covered_day_count: Observed::Missing,
            standby: false,
            cleanup_safety: CleanupSafety::Clear,
            memory_rate_per_mib_month: rate,
            reserved_unit_rate_per_month: None,
        }
    }

    fn service_ev(units: i128, assigned: Observed, rate: Option<i128>) -> ContainerEvidence {
        ContainerEvidence {
            kind: ResourceKind::EcsService,
            requested_mib: Observed::Missing,
            p95_used_mib: Observed::Missing,
            task_definition_revision: Observed::Missing,
            task_definition_family: ObservedFamily::missing(),
            active_task_definition_revision: Observed::Missing,
            active_task_definition_family: ObservedFamily::missing(),
            metric_task_definition_revision: Observed::Missing,
            metric_task_definition_family: ObservedFamily::missing(),
            memory_window_task_definition_revision: Observed::Missing,
            memory_window_task_definition_family: ObservedFamily::missing(),
            memory_window_start_day: Observed::Missing,
            memory_window_end_day: Observed::Missing,
            memory_window_sample_count: Observed::Missing,
            memory_window_required_sample_count: Observed::Missing,
            memory_window_covered_day_count: Observed::Missing,
            p95_sample_count: Observed::Missing,
            p95_required_sample_count: Observed::Missing,
            p95_covered_day_count: Observed::Missing,
            p95_window_start_day: Observed::Missing,
            p95_window_end_day: Observed::Missing,
            memory_window_complete: false,
            reserved_units: Observed::Known(units),
            assigned_tasks: assigned,
            schedule_window_start_day: Observed::Known(0),
            schedule_window_end_day: Observed::Known(30),
            schedule_window_covered_day_count: Observed::Known(30),
            task_history_start_day: Observed::Known(0),
            task_history_end_day: Observed::Known(30),
            task_history_covered_day_count: Observed::Known(30),
            standby: false,
            cleanup_safety: CleanupSafety::Clear,
            memory_rate_per_mib_month: None,
            reserved_unit_rate_per_month: rate,
        }
    }

    #[test]
    fn memory_priced_at_exact_25pct() {
        let c = classify(
            CheckId::LowRequestedMemory,
            memory_ev(1024, Observed::Known(256), Some(1)),
        );
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 768
            }
        );
    }

    #[test]
    fn memory_near_miss_one_mib_over_25pct() {
        let c = classify(
            CheckId::LowRequestedMemory,
            memory_ev(1024, Observed::Known(257), Some(1)),
        );
        assert_eq!(c, Classification::BelowThreshold { delta: 767 });
    }

    #[test]
    fn memory_priced_scales_with_rate() {
        let c = classify(
            CheckId::LowRequestedMemory,
            memory_ev(1024, Observed::Known(128), Some(3)),
        );
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 2688
            }
        );
    }

    #[test]
    fn memory_zero_delta_never_prices() {
        let c = classify(
            CheckId::LowRequestedMemory,
            memory_ev(0, Observed::Known(0), Some(5)),
        );
        assert_eq!(c, Classification::BelowThreshold { delta: 0 });
    }

    #[test]
    fn memory_missing_p95_is_not_assessed() {
        let c = classify(
            CheckId::LowRequestedMemory,
            memory_ev(1024, Observed::Missing, Some(1)),
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::MissingP95Usage)
        );
    }

    #[test]
    fn memory_partial_p95_is_not_assessed() {
        let c = classify(
            CheckId::LowRequestedMemory,
            memory_ev(1024, Observed::Partial, Some(1)),
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::IncompleteWindow)
        );
    }

    #[test]
    fn memory_missing_revision_is_not_assessed() {
        let mut ev = memory_ev(1024, Observed::Known(256), Some(1));
        ev.task_definition_revision = Observed::Missing;
        assert_eq!(
            classify(CheckId::LowRequestedMemory, ev),
            Classification::NotAssessed(NotAssessedReason::MissingTaskDefinitionRevision)
        );
    }

    #[test]
    fn memory_incomplete_window_is_not_assessed() {
        let mut ev = memory_ev(1024, Observed::Known(256), Some(1));
        ev.memory_window_complete = false;
        assert_eq!(
            classify(CheckId::LowRequestedMemory, ev),
            Classification::NotAssessed(NotAssessedReason::IncompleteWindow)
        );
    }

    #[test]
    fn memory_interval_shorter_than_thirty_days_is_not_assessed() {
        let mut ev = memory_ev(1024, Observed::Known(256), Some(1));
        ev.memory_window_start_day = Observed::Known(0);
        ev.memory_window_end_day = Observed::Known(29);
        assert_eq!(
            classify(CheckId::LowRequestedMemory, ev),
            Classification::NotAssessed(NotAssessedReason::IncompleteWindow)
        );
    }

    #[test]
    fn memory_interval_missing_endpoint_is_not_assessed() {
        let mut ev = memory_ev(1024, Observed::Known(256), Some(1));
        ev.memory_window_end_day = Observed::Missing;
        assert_eq!(
            classify(CheckId::LowRequestedMemory, ev),
            Classification::NotAssessed(NotAssessedReason::IncompleteWindow)
        );
    }

    #[test]
    fn memory_interval_exactly_thirty_days_is_accepted() {
        let mut ev = memory_ev(1024, Observed::Known(256), Some(1));
        ev.memory_window_start_day = Observed::Known(10);
        ev.memory_window_end_day = Observed::Known(40);
        ev.p95_window_start_day = Observed::Known(10);
        ev.p95_window_end_day = Observed::Known(40);
        assert_eq!(
            classify(CheckId::LowRequestedMemory, ev),
            Classification::Priced {
                monthly_savings: 768
            }
        );
    }

    #[test]
    fn memory_missing_rate_is_not_assessed_not_priced_at_guess() {
        let c = classify(
            CheckId::LowRequestedMemory,
            memory_ev(1024, Observed::Known(256), None),
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::MissingUnitRate)
        );
    }

    #[test]
    fn memory_negative_requested_is_invalid_quantity() {
        let c = classify(
            CheckId::LowRequestedMemory,
            memory_ev(-5, Observed::Known(1), Some(1)),
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
    }

    #[test]
    fn memory_negative_p95_is_invalid_quantity() {
        let c = classify(
            CheckId::LowRequestedMemory,
            memory_ev(1024, Observed::Known(-1), Some(1)),
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
    }

    #[test]
    fn memory_negative_rate_is_invalid_rate_not_savings() {
        let c = classify(
            CheckId::LowRequestedMemory,
            memory_ev(1024, Observed::Known(256), Some(-1)),
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::InvalidRate)
        );
    }

    #[test]
    fn memory_overflow_is_not_assessed_not_panicked() {
        let c = classify(
            CheckId::LowRequestedMemory,
            memory_ev(i128::MAX, Observed::Known(i128::MAX / 2 + 1), Some(1)),
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
        );
    }

    #[test]
    fn memory_savings_overflow_is_not_assessed() {
        let c = classify(
            CheckId::LowRequestedMemory,
            memory_ev(i128::MAX, Observed::Known(1), Some(i128::MAX / 2)),
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
        );
    }

    #[test]
    fn reserved_priced_when_zero_assigned_over_complete_window() {
        let c = classify(
            CheckId::UnscheduledReservedCapacity,
            service_ev(3, Observed::Known(0), Some(10)),
        );
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 30
            }
        );
    }

    #[test]
    fn reserved_one_assigned_task_is_below_threshold() {
        let c = classify(
            CheckId::UnscheduledReservedCapacity,
            service_ev(3, Observed::Known(1), Some(10)),
        );
        assert_eq!(c, Classification::BelowThreshold { delta: 1 });
    }

    #[test]
    fn reserved_zero_units_never_prices() {
        let c = classify(
            CheckId::UnscheduledReservedCapacity,
            service_ev(0, Observed::Known(0), Some(10)),
        );
        assert_eq!(c, Classification::BelowThreshold { delta: 0 });
    }

    #[test]
    fn reserved_incomplete_schedule_is_not_assessed() {
        let mut ev = service_ev(3, Observed::Known(0), Some(10));
        ev.schedule_window_end_day = Observed::Known(0);
        ev.schedule_window_covered_day_count = Observed::Known(0);
        assert_eq!(
            classify(CheckId::UnscheduledReservedCapacity, ev),
            Classification::NotAssessed(NotAssessedReason::IncompleteWindow)
        );
    }

    #[test]
    fn reserved_incomplete_task_history_is_not_assessed() {
        let mut ev = service_ev(3, Observed::Known(0), Some(10));
        ev.task_history_end_day = Observed::Known(0);
        ev.task_history_covered_day_count = Observed::Known(0);
        assert_eq!(
            classify(CheckId::UnscheduledReservedCapacity, ev),
            Classification::NotAssessed(NotAssessedReason::IncompleteWindow)
        );
    }

    #[test]
    fn reserved_missing_assigned_count_is_not_assessed() {
        let c = classify(
            CheckId::UnscheduledReservedCapacity,
            service_ev(3, Observed::Missing, Some(10)),
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::MissingAssignedTaskCount)
        );
    }

    #[test]
    fn reserved_missing_units_is_not_assessed() {
        let mut ev = service_ev(3, Observed::Known(0), Some(10));
        ev.reserved_units = Observed::Missing;
        assert_eq!(
            classify(CheckId::UnscheduledReservedCapacity, ev),
            Classification::NotAssessed(NotAssessedReason::MissingReservedUnits)
        );
    }

    #[test]
    fn reserved_standby_is_excluded_without_pricing() {
        let mut ev = service_ev(3, Observed::Known(0), Some(10));
        ev.standby = true;
        assert_eq!(
            classify(CheckId::UnscheduledReservedCapacity, ev),
            Classification::Excluded {
                reason: ExclusionReason::Standby
            }
        );
    }

    #[test]
    fn reserved_missing_rate_is_not_assessed() {
        let c = classify(
            CheckId::UnscheduledReservedCapacity,
            service_ev(3, Observed::Known(0), None),
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::MissingUnitRate)
        );
    }

    #[test]
    fn reserved_negative_units_is_invalid_quantity() {
        let c = classify(
            CheckId::UnscheduledReservedCapacity,
            service_ev(-2, Observed::Known(0), Some(10)),
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
    }

    #[test]
    fn reserved_negative_rate_is_invalid_rate() {
        let c = classify(
            CheckId::UnscheduledReservedCapacity,
            service_ev(3, Observed::Known(0), Some(-10)),
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::InvalidRate)
        );
    }

    #[test]
    fn reserved_savings_overflow_is_not_assessed() {
        let c = classify(
            CheckId::UnscheduledReservedCapacity,
            service_ev(i128::MAX, Observed::Known(0), Some(2)),
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
        );
    }

    #[test]
    fn kind_isolates_each_check() {
        let c = classify(
            CheckId::UnscheduledReservedCapacity,
            memory_ev(1024, Observed::Known(256), Some(1)),
        );
        assert_eq!(c, Classification::NotEligible);
        let next_c = classify(
            CheckId::LowRequestedMemory,
            service_ev(3, Observed::Known(0), Some(10)),
        );
        assert_eq!(next_c, Classification::NotEligible);
    }

    #[test]
    fn classify_is_idempotent_no_double_counting() {
        let ev = memory_ev(1024, Observed::Known(256), Some(1));
        let a = classify(CheckId::LowRequestedMemory, ev);
        let b = classify(CheckId::LowRequestedMemory, ev);
        assert_eq!(a, b);
        let ev2 = service_ev(3, Observed::Known(0), Some(10));
        assert_eq!(
            classify(CheckId::UnscheduledReservedCapacity, ev2),
            classify(CheckId::UnscheduledReservedCapacity, ev2)
        );
    }

    #[test]
    fn each_subject_prices_only_its_own_id() {
        let ev = memory_ev(1024, Observed::Known(256), Some(1));
        assert_eq!(
            classify(CheckId::LowRequestedMemory, ev),
            Classification::Priced {
                monthly_savings: 768
            }
        );
        assert_eq!(
            classify(CheckId::UnscheduledReservedCapacity, ev),
            Classification::NotEligible
        );
        let ev2 = service_ev(3, Observed::Known(0), Some(10));
        assert_eq!(
            classify(CheckId::UnscheduledReservedCapacity, ev2),
            Classification::Priced {
                monthly_savings: 30
            }
        );
        assert_eq!(
            classify(CheckId::LowRequestedMemory, ev2),
            Classification::NotEligible
        );
    }

    #[test]
    fn policy_table_has_separate_evidenced_ids() {
        let [memory, reservation] = CHECKS;
        assert_eq!(memory.id, CheckId::LowRequestedMemory);
        assert_eq!(memory.eligible_kind, ResourceKind::EcsTaskDefinition);
        assert!(memory.aws_source.contains("CloudWatch"));
        assert!(memory.lookback.contains("30 consecutive days"));
        assert_eq!(reservation.id, CheckId::UnscheduledReservedCapacity);
        assert_eq!(reservation.eligible_kind, ResourceKind::EcsService);
        assert!(reservation.aws_source.contains("scheduling history"));
        assert!(reservation.exclusions.contains("standby"));
    }

    #[test]
    fn check_id_strings_are_stable() {
        assert_eq!(
            CheckId::LowRequestedMemory.as_str(),
            "containers.low_requested_memory"
        );
        assert_eq!(
            CheckId::UnscheduledReservedCapacity.as_str(),
            "containers.unscheduled_reserved_capacity"
        );
    }
}

#[cfg(not(inventory_verus))]
#[path = "wcontainers02/savings.rs"]
pub mod savings;
