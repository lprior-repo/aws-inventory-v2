#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(flux, flux::reflect)]
pub enum ActionUrgency {
    Critical,
    High,
    Medium,
    Low,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(flux, flux::reflect)]
pub enum DayWindow {
    First,
    Second,
    Third,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    flux,
    flux::sig(fn(day: u16, has_urgency: bool, has_day: bool) -> u8{code:
        ((!has_urgency || !has_day || day > 90) => code == 0)
        && (has_urgency && has_day && day <= 30 => code == 1)
        && (has_urgency && has_day && day > 30 && day <= 60 => code == 2)
        && (has_urgency && has_day && day > 60 && day <= 90 => code == 3)
    })
)]
#[cfg_attr(
    inventory_verus,
    verus_spec(code => ensures code == window_code_spec(day, has_urgency, has_day),)
)]
pub(crate) fn window_code(day: u16, has_urgency: bool, has_day: bool) -> u8 {
    if !has_urgency || !has_day {
        0
    } else if day <= 30 {
        1
    } else if day <= 60 {
        2
    } else if day <= 90 {
        3
    } else {
        0
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(window => ensures window == action_window_spec(day, urgency),)
)]
pub(crate) fn scheduled_window(
    day: Option<u16>,
    urgency: Option<ActionUrgency>,
) -> Option<DayWindow> {
    let (day_value, has_urgency, has_day) = match (day, urgency) {
        (Some(value), Some(_)) => (value, true, true),
        (Some(value), None) => (value, false, true),
        (None, Some(_)) => (0, true, false),
        (None, None) => (0, false, false),
    };
    match window_code(day_value, has_urgency, has_day) {
        1 => Some(DayWindow::First),
        2 => Some(DayWindow::Second),
        3 => Some(DayWindow::Third),
        _ => None,
    }
}

#[cfg(inventory_verus)]
verus! {
    pub(crate) open spec fn window_code_spec(
        day: u16,
        has_urgency: bool,
        has_day: bool,
    ) -> u8 {
        if !has_urgency || !has_day { 0 }
        else if day <= 30 { 1 }
        else if day <= 60 { 2 }
        else if day <= 90 { 3 }
        else { 0 }
    }

    pub(crate) open spec fn action_window_spec(
        day: Option<u16>,
        urgency: Option<ActionUrgency>,
    ) -> Option<DayWindow> {
        match (urgency, day) {
            (Some(_), Some(value)) =>
                if value <= 30 { Some(DayWindow::First) }
                else if value <= 60 { Some(DayWindow::Second) }
                else if value <= 90 { Some(DayWindow::Third) }
                else { None },
            _ => None,
        }
    }

    pub(crate) proof fn window_code_spec_has_exact_boundaries(
        day: u16,
        has_urgency: bool,
        has_day: bool,
    )
        ensures window_code_spec(day, has_urgency, has_day)
            == if !has_urgency || !has_day { 0u8 }
               else if day <= 30 { 1u8 }
               else if day <= 60 { 2u8 }
               else if day <= 90 { 3u8 }
               else { 0u8 },
    {
        if !has_urgency || !has_day {
            assert(window_code_spec(day, has_urgency, has_day) == 0u8);
        } else if day <= 30 {
            assert(window_code_spec(day, has_urgency, has_day) == 1u8);
        } else if day <= 60 {
            assert(day > 30);
            assert(window_code_spec(day, has_urgency, has_day) == 2u8);
        } else if day <= 90 {
            assert(day > 60);
            assert(window_code_spec(day, has_urgency, has_day) == 3u8);
        } else {
            assert(window_code_spec(day, has_urgency, has_day) == 0u8);
        }
    }

    pub(crate) proof fn scheduled_days_preserve_all_three_ranges(
        day: u16,
        urgency: ActionUrgency,
    )
        requires day <= 90,
        ensures action_window_spec(Some(day), Some(urgency))
            == if day <= 30 { Some(DayWindow::First) }
               else if day <= 60 { Some(DayWindow::Second) }
               else { Some(DayWindow::Third) },
    {
        window_code_spec_has_exact_boundaries(day, true, true);
        if day <= 30 {
            assert(action_window_spec(Some(day), Some(urgency)) == Some(DayWindow::First));
        } else if day <= 60 {
            assert(day > 30);
            assert(action_window_spec(Some(day), Some(urgency)) == Some(DayWindow::Second));
        } else {
            assert(day > 60);
            assert(action_window_spec(Some(day), Some(urgency)) == Some(DayWindow::Third));
        }
    }

    pub(crate) proof fn missing_prioritization_stays_unprioritized(
        day: Option<u16>,
        urgency: Option<ActionUrgency>,
    )
        requires urgency.is_none() || day.is_none(),
        ensures action_window_spec(day, urgency) == None,
    {
        match (urgency, day) {
            (None, _) | (_, None) => assert(action_window_spec(day, urgency) == None),
            _ => assert(false),
        }
    }
}
