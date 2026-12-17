//! The hover tip over an estate dot: the resource's name, then its friendly kind, account and
//! region. It is due once the pointer has rested on the dot for [`TIP_REST`] seconds.

/// Seconds the pointer must rest on a dot before its tip shows.
pub(super) const TIP_REST: f64 = 0.3;

/// The tip for one resource: its name on the first line, then the friendly kind, account and
/// region joined by middle dots. An empty part is left out.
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

/// Whether a pointer that started resting on a dot at `rest_from` has rested long enough at
/// `now`. A clock that went backwards is not due.
pub(super) fn tip_due(rest_from: f64, now: f64) -> bool {
    now - rest_from >= TIP_REST
}

/// What the rest clock does on one frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct RestStep {
    /// When the pointer started resting, after this frame.
    pub rest_from: Option<f64>,
    /// The tip is due now and should show.
    pub show: bool,
    /// The clock still needs frames to reach its delay.
    pub keeps_frames: bool,
}

/// One frame of the rest clock. `reset` restarts it (the tip's inputs changed, or the camera
/// moved this frame); `resting` says the pointer is on a dot that may show a tip; `shown` says
/// the tip is already up. A reset with the pointer resting starts the clock on this frame.
pub(super) fn rest_step(
    rest_from: Option<f64>,
    reset: bool,
    resting: bool,
    shown: bool,
    time: f64,
) -> RestStep {
    let rest_from = if reset { None } else { rest_from };
    if !resting || shown {
        return RestStep {
            rest_from,
            show: false,
            keeps_frames: false,
        };
    }
    let since = rest_from.unwrap_or(time);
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
        // Frames during the glide: the camera moves, so each frame resets and nothing rests.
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
        // The glide's last frame: the camera has settled, so the pointer rests and the clock arms.
        let armed = rest_step(rest_from, false, true, false, 2.0);
        assert_eq!(armed.rest_from, Some(2.0));
        assert!(armed.keeps_frames && !armed.show);
        // Frames before the delay keep the clock running; the delay then shows the tip.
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
