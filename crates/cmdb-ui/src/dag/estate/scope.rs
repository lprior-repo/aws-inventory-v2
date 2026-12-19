//! The service scope: one service's chip picked above the map dims every other service's dots
//! and lines, and the scope line names the choice. The chips are one page of the services by
//! size, [`CHIP_SLOTS`] at a time, with a pager to the others.

use super::model::ServiceEntry;
use crate::dag::widget::paint_style::rgb;

pub use super::chip_window::{CHIP_SLOTS, Window, chip_window, page_count, page_of};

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

/// The chips for the services on one page, in rank order.
pub fn service_chips(window: &[ServiceEntry]) -> Vec<ServiceChip> {
    window
        .iter()
        .map(|service| {
            let mut text = if service.count > 0 {
                format!("{} · {}", service.name, service.count)
            } else {
                service.name.clone()
            };
            if service.excluded > 0 {
                text.push_str(&format!(" · {} excluded", service.excluded));
            }
            if service.unknown > 0 {
                text.push_str(&format!(" · {} unknown", service.unknown));
            }
            if service.unreadable > 0 {
                text.push_str(&format!(" · {} unreadable", service.unreadable));
            }
            ServiceChip {
                text,
                color: service.color,
            }
        })
        .collect()
}

/// The services on the chip page `page` of `services`, by rank: the page clamped to the last.
pub fn page_services(services: &[ServiceEntry], page: usize) -> &[ServiceEntry] {
    let window = chip_window(services.len(), page);
    let end = window.start.saturating_add(window.len);
    services.get(window.start..end).unwrap_or_default()
}

/// The page `page` clamped to the last page of `total` services.
pub fn clamp_page(total: usize, page: usize) -> usize {
    page.min(page_count(total).saturating_sub(1))
}

/// The pager label for the page `page` of `total` services, such as `1–12 of 37`; empty when
/// there are no services.
pub fn page_label(total: usize, page: usize) -> String {
    if total == 0 {
        return String::new();
    }
    let window = chip_window(total, page);
    let first = window.start.saturating_add(1);
    let last = window.start.saturating_add(window.len);
    format!("{first}\u{2013}{last} of {total}")
}

/// Whether a service called `name` is in `services`, so a scope can be kept or cleared. Every
/// service can be scoped, so the scope is dropped only when its service has gone.
pub fn is_service(services: &[ServiceEntry], name: &str) -> bool {
    services.iter().any(|service| service.name == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn service(name: &str, count: usize) -> ServiceEntry {
        ServiceEntry {
            name: name.to_owned(),
            count,
            excluded: 0,
            unknown: 0,
            unreadable: 0,
            explanations: Vec::new(),
            color: 0x6f9fd8,
        }
    }

    fn services(count: usize) -> Vec<ServiceEntry> {
        (0..count)
            .map(|rank| service(&format!("Svc{rank:02}"), 200 - rank))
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
    fn given_a_full_first_page_when_chips_are_listed_then_each_has_its_name_and_count() {
        let all = services(12);
        let chips = service_chips(page_services(&all, 0));
        assert_eq!(chips.len(), 12);
        assert_eq!(
            chips.first().map(|chip| chip.text.as_str()),
            Some("Svc00 · 200")
        );
        assert_eq!(
            chips.last().map(|chip| chip.text.as_str()),
            Some("Svc11 · 189")
        );
    }

    #[test]
    fn given_excluded_only_service_when_chips_are_listed_then_the_excluded_count_remains_visible() {
        let mut service = service("S3", 0);
        service.excluded = 7;
        assert_eq!(
            service_chips(&[service])
                .first()
                .map(|chip| chip.text.as_str()),
            Some("S3 · 7 excluded")
        );
    }

    #[test]
    fn given_fourteen_services_when_page_two_is_listed_then_it_shows_the_last_two() {
        let all = services(14);
        let page = page_services(&all, 1);
        assert_eq!(page.len(), 2);
        assert_eq!(page.first().map(|s| s.name.as_str()), Some("Svc12"));
        assert_eq!(service_chips(page).len(), 2);
    }

    #[test]
    fn given_a_page_past_the_last_when_listed_then_the_last_page_shows() {
        let all = services(14);
        assert_eq!(page_services(&all, 9), page_services(&all, 1));
    }

    #[test]
    fn given_one_service_when_chips_are_listed_then_there_is_one_chip() {
        let all = services(1);
        assert_eq!(service_chips(page_services(&all, 0)).len(), 1);
    }

    #[test]
    fn given_no_services_when_chips_are_listed_then_there_are_none() {
        assert!(service_chips(page_services(&[], 0)).is_empty());
        assert_eq!(page_label(0, 0), "");
    }

    #[test]
    fn given_a_page_when_its_label_is_written_then_it_reads_first_to_last_of_total() {
        assert_eq!(page_label(37, 0), "1\u{2013}12 of 37");
        assert_eq!(page_label(37, 1), "13\u{2013}24 of 37");
        assert_eq!(page_label(37, 3), "37\u{2013}37 of 37");
        assert_eq!(page_label(12, 0), "1\u{2013}12 of 12");
        assert_eq!(page_label(1, 0), "1\u{2013}1 of 1");
    }

    #[test]
    fn given_a_page_past_the_last_when_labelled_then_the_label_is_the_last_page() {
        assert_eq!(page_label(37, 99), page_label(37, 3));
    }

    #[test]
    fn given_a_service_on_any_page_when_checked_then_it_is_a_service() {
        let all = services(30);
        assert!(is_service(&all, "Svc00"));
        assert!(is_service(&all, "Svc29"));
        assert!(!is_service(&all, "Gone"));
    }

    #[test]
    fn given_the_page_when_clamped_then_it_stays_within_the_pages() {
        assert_eq!(clamp_page(37, 99), 3);
        assert_eq!(clamp_page(37, 2), 2);
        assert_eq!(clamp_page(0, 5), 0);
    }
}
