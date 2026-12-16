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
}
