//! The service scope: one service's chip picked above the map dims every other service's dots
//! and lines, and the scope line names the choice. The chips are the services by size, up to
//! [`CHIP_LIMIT`]; the rest are counted in one plain line.

use super::model::ServiceEntry;
use crate::dag::widget::paint_style::rgb;

/// Most service chips shown; the rest fold into one `+ n more` line.
pub const CHIP_LIMIT: usize = 12;

/// One service chip: its text (name and resource count) and its dot colour.
#[derive(Clone, Debug, PartialEq)]
pub struct ServiceChip {
    pub text: String,
    pub color: u32,
}

/// The linear RGB of a service colour, for a chip's swatch.
pub fn swatch(color: u32) -> [f32; 3] {
    rgb(color)
}

/// The scope after a chip is clicked: a chip that is already the scope clears it, any other
/// chip becomes the scope.
pub fn toggle(current: Option<&str>, clicked: &str) -> Option<String> {
    if current == Some(clicked) {
        None
    } else {
        Some(clicked.to_owned())
    }
}

/// The scope line above the map.
pub fn scope_line(scope: Option<&str>) -> String {
    match scope {
        None => "All services".to_owned(),
        Some(service) => format!("All services › {service}"),
    }
}

/// The chips for the first [`CHIP_LIMIT`] services, in rank order.
pub fn service_chips(services: &[ServiceEntry]) -> Vec<ServiceChip> {
    services
        .iter()
        .take(CHIP_LIMIT)
        .map(|service| ServiceChip {
            text: format!("{} · {}", service.name, service.count),
            color: service.color,
        })
        .collect()
}

/// Whether the service called `name` has a chip, so the user can see and clear its scope.
/// A scope on a service outside the chips would dim the map with nothing to click.
pub fn is_chipped(services: &[ServiceEntry], name: &str) -> bool {
    services
        .iter()
        .take(CHIP_LIMIT)
        .any(|service| service.name == name)
}

/// The overflow line when there are more services than chips.
pub fn more_text(services: usize) -> Option<String> {
    services
        .checked_sub(CHIP_LIMIT)
        .filter(|rest| *rest > 0)
        .map(|rest| format!("+ {rest} more"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn service(name: &str, count: usize) -> ServiceEntry {
        ServiceEntry {
            name: name.to_owned(),
            count,
            color: 0x6f9fd8,
        }
    }

    fn services(count: usize) -> Vec<ServiceEntry> {
        (0..count)
            .map(|rank| service(&format!("Svc{rank:02}"), 20 - rank))
            .collect()
    }

    #[test]
    fn given_no_scope_when_a_service_is_clicked_then_that_service_becomes_the_scope() {
        assert_eq!(toggle(None, "EC2"), Some("EC2".to_owned()));
    }

    #[test]
    fn given_a_scope_when_the_same_service_is_clicked_then_the_scope_clears() {
        assert_eq!(toggle(Some("EC2"), "EC2"), None);
    }

    #[test]
    fn given_a_scope_when_another_service_is_clicked_then_the_scope_switches() {
        assert_eq!(toggle(Some("EC2"), "S3"), Some("S3".to_owned()));
    }

    #[test]
    fn given_no_scope_when_its_line_is_written_then_it_reads_all_services() {
        assert_eq!(scope_line(None), "All services");
    }

    #[test]
    fn given_a_scope_when_its_line_is_written_then_it_names_the_service_after_a_chevron() {
        assert_eq!(scope_line(Some("EC2")), "All services › EC2");
    }

    #[test]
    fn given_twelve_services_when_chips_are_listed_then_each_has_its_name_count_and_no_overflow() {
        let all = services(12);
        let chips = service_chips(&all);
        assert_eq!(chips.len(), 12);
        assert_eq!(
            chips.first().map(|chip| chip.text.as_str()),
            Some("Svc00 · 20")
        );
        assert_eq!(
            chips.last().map(|chip| chip.text.as_str()),
            Some("Svc11 · 9")
        );
        assert_eq!(more_text(all.len()), None);
    }

    #[test]
    fn given_fourteen_services_when_chips_are_listed_then_twelve_show_and_the_rest_fold_into_more()
    {
        let all = services(14);
        assert_eq!(service_chips(&all).len(), CHIP_LIMIT);
        assert_eq!(more_text(all.len()).as_deref(), Some("+ 2 more"));
    }

    #[test]
    fn given_one_service_when_chips_are_listed_then_there_is_one_chip_and_no_overflow() {
        let all = services(1);
        assert_eq!(service_chips(&all).len(), 1);
        assert_eq!(more_text(all.len()), None);
    }

    #[test]
    fn given_a_service_at_the_last_chip_when_checked_then_it_is_chipped() {
        let all = services(14);
        let last_chip = all
            .get(CHIP_LIMIT.saturating_sub(1))
            .map(|s| s.name.clone());
        assert!(last_chip.is_some_and(|name| is_chipped(&all, &name)));
    }

    #[test]
    fn given_a_service_past_the_chips_when_checked_then_it_is_not_chipped() {
        let all = services(14);
        assert!(!is_chipped(&all, "Svc12"));
        assert!(!is_chipped(&all, "Svc13"));
        assert!(!is_chipped(&all, "Gone"));
    }

    #[test]
    fn given_no_services_when_chips_are_listed_then_there_are_none() {
        assert!(service_chips(&[]).is_empty());
        assert_eq!(more_text(0), None);
    }
}
