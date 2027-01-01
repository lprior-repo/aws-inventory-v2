pub(super) const TIP_REST: f64 = 0.3;

pub(super) fn single_line(text: &str) -> String {
    text.replace(
        [
            '\r', '\n', '\u{000b}', '\u{000c}', '\u{0085}', '\u{2028}', '\u{2029}',
        ],
        " ",
    )
}

pub(super) fn tip_text(name: &str, kind: &str, account: &str, region: &str) -> String {
    let details: Vec<&str> = [kind, account, region]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect();
    if details.is_empty() {
        name.to_owned()
    } else {
        format!("{name}\n{}", details.join(" · "))
    }
}

pub(super) fn tip_due(rest_from: f64, now: f64) -> bool {
    rest_from.is_finite() && now.is_finite() && now - rest_from >= TIP_REST
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct RestStep {
    pub rest_from: Option<f64>,
    pub show: bool,
    pub keeps_frames: bool,
}

pub(super) fn rest_step(
    rest_from: Option<f64>,
    reset: bool,
    resting: bool,
    shown: bool,
    time: f64,
) -> RestStep {
    let inner_rest_from = if reset {
        None
    } else {
        rest_from.filter(|since| since.is_finite())
    };
    if !resting || shown {
        return RestStep {
            rest_from: inner_rest_from,
            show: false,
            keeps_frames: false,
        };
    }
    if !time.is_finite() {
        return RestStep {
            rest_from: inner_rest_from,
            show: false,
            keeps_frames: true,
        };
    }
    let since = inner_rest_from.unwrap_or(time);
    let due = tip_due(since, time);
    RestStep {
        rest_from: Some(since),
        show: due,
        keeps_frames: !due,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_a_resource_when_its_tip_is_written_then_name_comes_first_and_kind_account_region_follow()
     {
        assert_eq!(
            tip_text(
                "backstage-portal-task",
                "EC2 · Instance",
                "123456789012",
                "eu-west-1"
            ),
            "backstage-portal-task\nEC2 · Instance · 123456789012 · eu-west-1"
        );
    }

    #[test]
    fn given_a_resource_without_an_account_when_its_tip_is_written_then_the_empty_part_is_dropped()
    {
        assert_eq!(
            tip_text("vpc-a", "EC2 · VPC", "", "us-east-1"),
            "vpc-a\nEC2 · VPC · us-east-1"
        );
    }

    #[test]
    fn invalid_clock_ticks_do_not_poison_the_rest_timer() {
        for invalid in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert!(!tip_due(1.0, invalid));
            assert!(!tip_due(invalid, 2.0));
            let first = rest_step(None, false, true, false, invalid);
            assert_eq!(first.rest_from, None);
            assert!(!first.show && first.keeps_frames);
            let armed = rest_step(first.rest_from, false, true, false, 2.0);
            assert_eq!(armed.rest_from, Some(2.0));
            let waiting = rest_step(armed.rest_from, false, true, false, invalid);
            assert_eq!(waiting.rest_from, Some(2.0));
            assert!(!waiting.show && waiting.keeps_frames);
            assert!(rest_step(waiting.rest_from, false, true, false, 2.31).show);

            let recovered = rest_step(Some(invalid), false, true, false, 2.0);
            assert_eq!(recovered.rest_from, Some(2.0));
            assert!(!recovered.show && recovered.keeps_frames);
        }
    }

    #[test]
    fn given_a_pointer_that_has_rested_past_the_delay_when_checked_then_the_tip_is_due() {
        assert!(tip_due(10.0, 10.31));
        assert!(tip_due(10.0, 11.0));
    }

    #[test]
    fn given_a_pointer_that_has_rested_less_than_the_delay_when_checked_then_the_tip_is_not_due() {
        assert!(!tip_due(10.0, 10.0));
        assert!(!tip_due(10.0, 10.29));
    }

    #[test]
    fn given_a_clock_that_went_backwards_when_checked_then_the_tip_is_not_due() {
        assert!(!tip_due(10.0, 9.0));
    }

    #[test]
    fn given_a_glide_that_ends_over_a_dot_when_its_last_frame_runs_then_the_clock_arms_and_the_tip_shows()
     {
        let mut rest_from = None;
        for frame in 0..5 {
            let step = rest_step(
                rest_from,
                true,
                false,
                false,
                1.0 + f64::from(frame) * 0.016,
            );
            assert_eq!(step.rest_from, None);
            assert!(!step.keeps_frames);
            rest_from = step.rest_from;
        }
        let armed = rest_step(rest_from, false, true, false, 2.0);
        assert_eq!(armed.rest_from, Some(2.0));
        assert!(armed.keeps_frames && !armed.show);
        let waiting = rest_step(armed.rest_from, false, true, false, 2.2);
        assert!(waiting.keeps_frames && !waiting.show);
        let due = rest_step(waiting.rest_from, false, true, false, 2.31);
        assert!(due.show && !due.keeps_frames);
    }

    #[test]
    fn given_a_glide_that_still_moves_when_checked_then_the_clock_does_not_arm() {
        let step = rest_step(Some(1.0), true, false, false, 1.5);
        assert_eq!(step.rest_from, None);
        assert!(!step.show && !step.keeps_frames);
    }

    #[test]
    fn given_a_tip_already_showing_when_checked_then_the_clock_is_idle() {
        let step = rest_step(Some(1.0), false, true, true, 9.0);
        assert!(!step.show && !step.keeps_frames);
    }

    #[test]
    fn given_a_pointer_leaving_a_dot_when_its_frame_runs_then_the_clock_restarts_on_the_next_dot() {
        let left = rest_step(Some(1.0), true, false, false, 1.2);
        assert_eq!(left.rest_from, None);
        let next = rest_step(left.rest_from, true, true, false, 1.3);
        assert_eq!(next.rest_from, Some(1.3));
        assert!(next.keeps_frames);
    }
}
