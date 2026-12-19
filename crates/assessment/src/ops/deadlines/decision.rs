#[cfg(inventory_verus)]
use vstd::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum DeadlineBucket {
    Overdue,
    DueToday,
    Within30Days,
    Days31To60,
    Days61To90,
    Days91To180,
    Beyond180Days,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum SignalState {
    Pending,
    Resolved,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum DeadlineClass {
    Pending {
        days_remaining: i64,
        bucket: DeadlineBucket,
    },
    Resolved,
    Unknown,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        Some(days) => (days as int) == deadline_epoch_day as int - as_of_epoch_day as int,
        None => !difference_fits(as_of_epoch_day, deadline_epoch_day),
    },
))]
#[cfg_attr(flux, flux::sig(fn(as_of_epoch_day: i64, deadline_epoch_day: i64) -> Option<i64>))]
pub fn days_remaining(as_of_epoch_day: i64, deadline_epoch_day: i64) -> Option<i64> {
    deadline_epoch_day.checked_sub(as_of_epoch_day)
}

#[cfg(inventory_verus)]
verus! {
    pub closed spec fn difference_fits(as_of_epoch_day: i64, deadline_epoch_day: i64) -> bool {
        i64::MIN as int <= deadline_epoch_day as int - as_of_epoch_day as int
            <= i64::MAX as int
    }

    pub open spec fn bucket_from_days(days: int) -> DeadlineBucket {
        if days < 0 {
            DeadlineBucket::Overdue
        } else if days == 0 {
            DeadlineBucket::DueToday
        } else if days <= 30 {
            DeadlineBucket::Within30Days
        } else if days <= 60 {
            DeadlineBucket::Days31To60
        } else if days <= 90 {
            DeadlineBucket::Days61To90
        } else if days <= 180 {
            DeadlineBucket::Days91To180
        } else {
            DeadlineBucket::Beyond180Days
        }
    }

    pub open spec fn classify_deadline_spec(
        state: SignalState,
        remaining_days: Option<i64>,
    ) -> DeadlineClass {
        match state {
            SignalState::Resolved => DeadlineClass::Resolved,
            SignalState::Unknown => DeadlineClass::Unknown,
            SignalState::Pending => match remaining_days {
                Some(days) => DeadlineClass::Pending {
                    days_remaining: days,
                    bucket: bucket_from_days(days as int),
                },
                None => DeadlineClass::Unknown,
            },
        }
    }
}

#[cfg_attr(flux, flux::sig(fn(days: int) -> DeadlineBucket[
    if days < 0 { 0 } else if days == 0 { 1 } else if days <= 30 { 2 }
    else if days <= 60 { 3 } else if days <= 90 { 4 } else if days <= 180 { 5 } else { 6 }
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == bucket_from_days(days as int)))]
pub fn classify_bucket(days: i64) -> DeadlineBucket {
    if days < 0 {
        DeadlineBucket::Overdue
    } else if days == 0 {
        DeadlineBucket::DueToday
    } else if days <= 30 {
        DeadlineBucket::Within30Days
    } else if days <= 60 {
        DeadlineBucket::Days31To60
    } else if days <= 90 {
        DeadlineBucket::Days61To90
    } else if days <= 180 {
        DeadlineBucket::Days91To180
    } else {
        DeadlineBucket::Beyond180Days
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_deadline_spec(state, remaining_days),
))]
#[cfg_attr(flux, flux::sig(fn(state: SignalState, remaining_days: Option<i64>) -> DeadlineClass))]
pub fn classify_deadline(state: SignalState, remaining_days: Option<i64>) -> DeadlineClass {
    match state {
        SignalState::Resolved => DeadlineClass::Resolved,
        SignalState::Unknown => DeadlineClass::Unknown,
        SignalState::Pending => match remaining_days {
            Some(days_remaining) => DeadlineClass::Pending {
                days_remaining,
                bucket: classify_bucket(days_remaining),
            },
            None => DeadlineClass::Unknown,
        },
    }
}
