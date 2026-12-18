#[cfg(inventory_verus)]
use vstd::prelude::*;

use crate::evidence::fact::{NextAction, StableId};
use crate::evidence::view::{AssessmentView, FindingView};
use inventory_core::inventory::ResourceKey;

pub(crate) mod decision;
#[cfg(test)]
mod tests;
pub use decision::ActionUrgency;

pub const MAX_ACTION_PLAN_ITEMS: usize =
    crate::evidence::view::MAX_SECTIONS * crate::evidence::view::MAX_FINDINGS;

const ACTION_WINDOWS: [(u16, u16); 3] = [(0, 30), (31, 60), (61, 90)];

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActionScheduleInput<'a> {
    finding_id: StableId,
    resource: &'a ResourceKey,
    urgency: Option<ActionUrgency>,
    day: Option<u16>,
}

impl<'a> ActionScheduleInput<'a> {
    pub const fn new(
        finding_id: StableId,
        resource: &'a ResourceKey,
        urgency: Option<ActionUrgency>,
        day: Option<u16>,
    ) -> Self {
        Self {
            finding_id,
            resource,
            urgency,
            day,
        }
    }

    pub const fn finding_id(self) -> StableId {
        self.finding_id
    }
    pub const fn resource(self) -> &'a ResourceKey {
        self.resource
    }
    pub const fn urgency(self) -> Option<ActionUrgency> {
        self.urgency
    }
    pub const fn day(self) -> Option<u16> {
        self.day
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlannedAction<'a> {
    finding_id: StableId,
    resource: &'a ResourceKey,
    rank: u32,
    next_action: NextAction,
    urgency: Option<ActionUrgency>,
    day: Option<u16>,
}

impl<'a> PlannedAction<'a> {
    pub const fn finding_id(self) -> StableId {
        self.finding_id
    }
    pub const fn resource(self) -> &'a ResourceKey {
        self.resource
    }
    pub const fn rank(self) -> u32 {
        self.rank
    }
    pub const fn next_action(self) -> NextAction {
        self.next_action
    }
    pub const fn urgency(self) -> Option<ActionUrgency> {
        self.urgency
    }
    pub const fn day(self) -> Option<u16> {
        self.day
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, PartialEq, Eq)]
pub struct ActionWindow<'a> {
    start_day: u16,
    end_day: u16,
    actions: Vec<PlannedAction<'a>>,
}

impl<'a> ActionWindow<'a> {
    fn new(start_day: u16, end_day: u16) -> Self {
        Self {
            start_day,
            end_day,
            actions: Vec::new(),
        }
    }

    pub const fn start_day(&self) -> u16 {
        self.start_day
    }
    pub const fn end_day(&self) -> u16 {
        self.end_day
    }
    pub fn actions(&self) -> &[PlannedAction<'a>] {
        &self.actions
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActionWindowEntry {
    finding_id: StableId,
    urgency: ActionUrgency,
    day: u16,
    next_action: NextAction,
}

impl ActionWindowEntry {
    pub const fn finding_id(self) -> StableId {
        self.finding_id
    }
    pub const fn urgency(self) -> ActionUrgency {
        self.urgency
    }
    pub const fn day(self) -> u16 {
        self.day
    }
    pub const fn next_action(self) -> NextAction {
        self.next_action
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionWindowReport {
    start_day: u16,
    end_day: u16,
    actions: Vec<ActionWindowEntry>,
}

impl ActionWindowReport {
    pub const fn start_day(&self) -> u16 {
        self.start_day
    }
    pub const fn end_day(&self) -> u16 {
        self.end_day
    }
    pub fn actions(&self) -> &[ActionWindowEntry] {
        &self.actions
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnprioritizedActionReport {
    finding_id: StableId,
    urgency: Option<ActionUrgency>,
    day: Option<u16>,
    next_action: NextAction,
}

impl UnprioritizedActionReport {
    pub const fn finding_id(self) -> StableId {
        self.finding_id
    }
    pub const fn urgency(self) -> Option<ActionUrgency> {
        self.urgency
    }
    pub const fn day(self) -> Option<u16> {
        self.day
    }
    pub const fn next_action(self) -> NextAction {
        self.next_action
    }
}

#[derive(Clone, Debug)]
pub struct ActionPlanReport {
    source_view_identity: std::sync::Arc<()>,
    windows: [ActionWindowReport; 3],
    unprioritized: Vec<UnprioritizedActionReport>,
}

impl PartialEq for ActionPlanReport {
    fn eq(&self, other: &Self) -> bool {
        self.windows == other.windows && self.unprioritized == other.unprioritized
    }
}

impl Eq for ActionPlanReport {}

impl ActionPlanReport {
    pub fn from_view<'view, 'schedule>(
        view: &AssessmentView<'view>,
        schedules: &[ActionScheduleInput<'schedule>],
    ) -> Result<Self, ActionPlanError> {
        let plan = ActionPlan::from_view(view, schedules)?;
        let [first, second, third] = &plan.windows;
        Ok(Self {
            source_view_identity: std::sync::Arc::clone(view.provenance_identity()),
            windows: [
                summarize_window(first)?,
                summarize_window(second)?,
                summarize_window(third)?,
            ],
            unprioritized: summarize_unprioritized(&plan.unprioritized)?,
        })
    }

    pub(crate) fn belongs_to_view(&self, view: &AssessmentView<'_>) -> bool {
        std::sync::Arc::ptr_eq(&self.source_view_identity, view.provenance_identity())
    }

    pub fn windows(&self) -> &[ActionWindowReport; 3] {
        &self.windows
    }
    pub fn unprioritized(&self) -> &[UnprioritizedActionReport] {
        &self.unprioritized
    }
    pub fn requires_review(&self) -> bool {
        !self.unprioritized.is_empty()
            || self
                .windows
                .iter()
                .flat_map(|window| &window.actions)
                .any(|action| action.next_action != NextAction::Assess)
    }
}

fn summarize_window(window: &ActionWindow<'_>) -> Result<ActionWindowReport, ActionPlanError> {
    let mut entries = Vec::new();
    entries
        .try_reserve_exact(window.actions.len())
        .map_err(|_| ActionPlanError::Allocation)?;
    for action in &window.actions {
        let (Some(urgency), Some(day)) = (action.urgency, action.day) else {
            return Err(ActionPlanError::InvalidPrioritization);
        };
        if day < window.start_day || day > window.end_day {
            return Err(ActionPlanError::InvalidPrioritization);
        }
        entries.push(ActionWindowEntry {
            finding_id: action.finding_id,
            urgency,
            day,
            next_action: action.next_action,
        });
    }
    Ok(ActionWindowReport {
        start_day: window.start_day,
        end_day: window.end_day,
        actions: entries,
    })
}

fn summarize_unprioritized(
    actions: &[PlannedAction<'_>],
) -> Result<Vec<UnprioritizedActionReport>, ActionPlanError> {
    let mut summaries = Vec::new();
    summaries
        .try_reserve_exact(actions.len())
        .map_err(|_| ActionPlanError::Allocation)?;
    summaries.extend(actions.iter().map(|action| UnprioritizedActionReport {
        finding_id: action.finding_id,
        urgency: action.urgency,
        day: action.day,
        next_action: action.next_action,
    }));
    Ok(summaries)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, PartialEq, Eq)]
pub struct ActionPlan<'a> {
    windows: [ActionWindow<'a>; 3],
    unprioritized: Vec<PlannedAction<'a>>,
}

impl<'a> ActionPlan<'a> {
    pub fn from_view<'schedule>(
        view: &AssessmentView<'a>,
        schedules: &[ActionScheduleInput<'schedule>],
    ) -> Result<Self, ActionPlanError> {
        let ordered_schedules = validate_schedules(view, schedules)?;
        let finding_count = view.findings().count();
        let mut windows =
            ACTION_WINDOWS.map(|(start_day, end_day)| ActionWindow::new(start_day, end_day));
        for window in &mut windows {
            window
                .actions
                .try_reserve_exact(finding_count)
                .map_err(|_| ActionPlanError::Allocation)?;
        }
        let mut unprioritized = Vec::new();
        unprioritized
            .try_reserve_exact(finding_count)
            .map_err(|_| ActionPlanError::Allocation)?;
        let mut plan = Self {
            windows,
            unprioritized,
        };
        for finding in view.findings() {
            let schedule =
                find_schedule(&ordered_schedules, finding.stable_id(), finding.resource());
            append_finding(&mut plan, finding, schedule)?;
        }
        Ok(plan)
    }

    pub fn windows(&self) -> &[ActionWindow<'a>; 3] {
        &self.windows
    }
    pub fn unprioritized(&self) -> &[PlannedAction<'a>] {
        &self.unprioritized
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(not(inventory_verus), derive(thiserror::Error))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ActionPlanError {
    #[cfg_attr(
        not(inventory_verus),
        error("action plan has more schedules than the supported finding bound")
    )]
    TooManySchedules,
    #[cfg_attr(
        not(inventory_verus),
        error("action plan contains duplicate schedules for qualified finding {finding_id:?}")
    )]
    DuplicateSchedule { finding_id: StableId },
    #[cfg_attr(
        not(inventory_verus),
        error("action plan cannot uniquely identify finding {finding_id:?} and resource")
    )]
    AmbiguousFinding { finding_id: StableId },
    #[cfg_attr(
        not(inventory_verus),
        error(
            "action schedule refers to a finding absent from the assessment view: {finding_id:?}"
        )
    )]
    UnknownFinding { finding_id: StableId },
    #[cfg_attr(not(inventory_verus), error("action plan allocation failed"))]
    Allocation,
    #[cfg_attr(
        not(inventory_verus),
        error("action plan contains an invalid prioritized action")
    )]
    InvalidPrioritization,
}

fn validate_schedules<'schedule, 'resource, 'view>(
    view: &AssessmentView<'view>,
    schedules: &'schedule [ActionScheduleInput<'resource>],
) -> Result<Vec<&'schedule ActionScheduleInput<'resource>>, ActionPlanError> {
    if schedules.len() > MAX_ACTION_PLAN_ITEMS {
        return Err(ActionPlanError::TooManySchedules);
    }
    let mut ordered: Vec<&'schedule ActionScheduleInput<'resource>> = Vec::new();
    ordered
        .try_reserve_exact(schedules.len())
        .map_err(|_| ActionPlanError::Allocation)?;
    ordered.extend(schedules.iter());
    ordered.sort_unstable_by(|left, right| {
        left.finding_id
            .cmp(&right.finding_id)
            .then_with(|| left.resource.cmp(right.resource))
    });
    if let Some([first, _]) = ordered.array_windows::<2>().find(|[left, right]| {
        left.finding_id == right.finding_id && left.resource == right.resource
    }) {
        return Err(ActionPlanError::DuplicateSchedule {
            finding_id: first.finding_id,
        });
    }
    let keys = validated_finding_keys(view)?;
    for schedule in &ordered {
        if keys
            .binary_search_by(|(id, resource)| {
                id.cmp(&schedule.finding_id)
                    .then_with(|| (*resource).cmp(schedule.resource))
            })
            .is_err()
        {
            return Err(ActionPlanError::UnknownFinding {
                finding_id: schedule.finding_id,
            });
        }
    }
    Ok(ordered)
}

fn validated_finding_keys<'view>(
    view: &AssessmentView<'view>,
) -> Result<Vec<(StableId, &'view ResourceKey)>, ActionPlanError> {
    let mut keys = Vec::new();
    keys.try_reserve_exact(view.findings().count())
        .map_err(|_| ActionPlanError::Allocation)?;
    keys.extend(
        view.findings()
            .map(|finding| (finding.stable_id(), finding.resource())),
    );
    keys.sort_unstable_by(|left, right| left.0.cmp(&right.0).then_with(|| left.1.cmp(right.1)));
    if let Some([first, _]) = keys
        .array_windows::<2>()
        .find(|[left, right]| left.0 == right.0 && left.1 == right.1)
    {
        return Err(ActionPlanError::AmbiguousFinding {
            finding_id: first.0,
        });
    }
    Ok(keys)
}

fn find_schedule<'schedule, 'resource>(
    schedules: &[&'schedule ActionScheduleInput<'resource>],
    finding_id: StableId,
    resource: &ResourceKey,
) -> Option<&'schedule ActionScheduleInput<'resource>> {
    schedules
        .binary_search_by(|schedule| {
            schedule
                .finding_id
                .cmp(&finding_id)
                .then_with(|| schedule.resource.cmp(resource))
        })
        .ok()
        .and_then(|index| schedules.get(index).copied())
}

fn append_finding<'a>(
    plan: &mut ActionPlan<'a>,
    finding: FindingView<'a>,
    schedule: Option<&ActionScheduleInput<'_>>,
) -> Result<(), ActionPlanError> {
    let item = PlannedAction {
        finding_id: finding.stable_id(),
        resource: finding.resource(),
        rank: finding.rank(),
        next_action: finding.next_action(),
        urgency: schedule.and_then(|input| input.urgency),
        day: schedule.and_then(|input| input.day),
    };
    let window = decision::scheduled_window(item.day, item.urgency);
    append_to_target(plan, window, item)
}

fn append_to_target<'a>(
    plan: &mut ActionPlan<'a>,
    window: Option<decision::DayWindow>,
    item: PlannedAction<'a>,
) -> Result<(), ActionPlanError> {
    let [first, second, third] = &mut plan.windows;
    match window {
        Some(decision::DayWindow::First) => append_to_window(first, item),
        Some(decision::DayWindow::Second) => append_to_window(second, item),
        Some(decision::DayWindow::Third) => append_to_window(third, item),
        None => {
            plan.unprioritized
                .try_reserve(1)
                .map_err(|_| ActionPlanError::Allocation)?;
            plan.unprioritized.push(item);
            Ok(())
        }
    }
}

fn append_to_window<'a>(
    window: &mut ActionWindow<'a>,
    item: PlannedAction<'a>,
) -> Result<(), ActionPlanError> {
    window
        .actions
        .try_reserve(1)
        .map_err(|_| ActionPlanError::Allocation)?;
    window.actions.push(item);
    Ok(())
}
