use super::model::ServiceEntry;
use crate::dag::widget::paint_style::rgb;

pub use super::chip_window::{CHIP_SLOTS, Window, chip_window, page_count, page_of};

#[derive(Clone, Debug, PartialEq)]
pub struct ServiceChip {
    pub text: String,
    pub color: u32,
}

#[must_use]
pub fn swatch(color: u32) -> [f32; 3] {
    rgb(color)
}

#[must_use]
pub fn toggle(current: Option<&str>, clicked: &str) -> Option<String> {
    if current == Some(clicked) {
        None
    } else {
        Some(clicked.to_owned())
    }
}

#[must_use]
pub fn service_chips(window: &[ServiceEntry]) -> Vec<ServiceChip> {
    window
        .iter()
        .map(|service| {
            let mut text = if service.count > 0 {
                format!(
                    "{} · {}",
                    service.name,
                    crate::naming::grouped(u64::try_from(service.count).unwrap_or(u64::MAX))
                )
            } else {
                service.name.clone()
            };
            crate::data::append_additional_records(
                &mut text,
                u64::try_from(service.excluded).unwrap_or(u64::MAX),
            );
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

#[must_use]
pub fn page_services(services: &[ServiceEntry], page: usize) -> &[ServiceEntry] {
    let window = chip_window(services.len(), page);
    let end = window.start.saturating_add(window.len);
    services.get(window.start..end).unwrap_or_default()
}

#[must_use]
pub fn clamp_page(total: usize, page: usize) -> usize {
    page.min(page_count(total).saturating_sub(1))
}

#[must_use]
pub fn page_label(total: usize, page: usize) -> String {
    if total == 0 {
        return String::new();
    }
    let window = chip_window(total, page);
    let first = window.start.saturating_add(1);
    let last = window.start.saturating_add(window.len);
    format!("{first}\u{2013}{last} of {total}")
}

#[must_use]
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
    fn given_thousands_of_resources_when_a_chip_is_listed_then_the_count_is_grouped() {
        assert_eq!(
            service_chips(&[service("Lambda", 2_560)])
                .first()
                .map(|chip| chip.text.as_str()),
            Some("Lambda · 2,560")
        );
    }

    #[test]
    fn given_a_full_first_page_when_chips_are_listed_then_each_has_its_name_and_count() {
        let all = services(8);
        let chips = service_chips(page_services(&all, 0));
        assert_eq!(chips.len(), 8);
        assert_eq!(
            chips.first().map(|chip| chip.text.as_str()),
            Some("Svc00 · 200")
        );
        assert_eq!(
            chips.last().map(|chip| chip.text.as_str()),
            Some("Svc07 · 193")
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
            Some("S3 · 7 metadata records")
        );
    }

    #[test]
    fn given_ten_services_when_page_two_is_listed_then_it_shows_the_last_two() {
        let all = services(10);
        let page = page_services(&all, 1);
        assert_eq!(page.len(), 2);
        assert_eq!(page.first().map(|s| s.name.as_str()), Some("Svc08"));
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
        assert_eq!(page_label(37, 0), "1\u{2013}8 of 37");
        assert_eq!(page_label(37, 1), "9\u{2013}16 of 37");
        assert_eq!(page_label(37, 4), "33\u{2013}37 of 37");
        assert_eq!(page_label(8, 0), "1\u{2013}8 of 8");
        assert_eq!(page_label(1, 0), "1\u{2013}1 of 1");
    }

    #[test]
    fn given_a_page_past_the_last_when_labelled_then_the_label_is_the_last_page() {
        assert_eq!(page_label(37, 99), page_label(37, 4));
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
        assert_eq!(clamp_page(37, 99), 4);
        assert_eq!(clamp_page(37, 2), 2);
        assert_eq!(clamp_page(0, 5), 0);
    }
}
