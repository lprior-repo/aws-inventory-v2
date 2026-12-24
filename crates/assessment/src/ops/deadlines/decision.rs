#[cfg(flux)]
extern crate flux_core;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(bucket: int))]
pub enum DeadlineBucket {
    #[cfg_attr(flux, flux::variant(DeadlineBucket[0]))]
    Overdue,
    #[cfg_attr(flux, flux::variant(DeadlineBucket[1]))]
    DueToday,
    #[cfg_attr(flux, flux::variant(DeadlineBucket[2]))]
    Within30Days,
    #[cfg_attr(flux, flux::variant(DeadlineBucket[3]))]
    Days31To60,
    #[cfg_attr(flux, flux::variant(DeadlineBucket[4]))]
    Days61To90,
    #[cfg_attr(flux, flux::variant(DeadlineBucket[5]))]
    Days91To180,
    #[cfg_attr(flux, flux::variant(DeadlineBucket[6]))]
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
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(as_of_epoch_day: i64, deadline_epoch_day: i64) -> Option<i64[deadline_epoch_day - as_of_epoch_day]>[i64::MIN <= deadline_epoch_day - as_of_epoch_day && deadline_epoch_day - as_of_epoch_day <= i64::MAX]))]
pub fn days_remaining(as_of_epoch_day: i64, deadline_epoch_day: i64) -> Option<i64> {
    deadline_epoch_day.checked_sub(as_of_epoch_day)
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn difference_fits(as_of_epoch_day: i64, deadline_epoch_day: i64) -> bool {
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

#[cfg_attr(flux, flux::sig(fn(days: i64[@d]) -> DeadlineBucket[
    if d < 0 { 0 } else if d == 0 { 1 } else if d <= 30 { 2 }
    else if d <= 60 { 3 } else if d <= 90 { 4 } else if d <= 180 { 5 } else { 6 }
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
