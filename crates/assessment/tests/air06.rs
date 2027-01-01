#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use inventory_assessment::report::branding::{Branding, ContactDetails};
use proptest::prelude::*;

#[test]
fn opted_in_branding_exposes_supplied_fields_to_the_actual_renderer_boundary() {
    let branding = Branding::new(
        true,
        Some("Northstar Research"),
        Some("logos/northstar.svg"),
        Some(ContactDetails::new(
            Some("Avery Chen"),
            Some("avery.chen@example.invalid"),
            Some("+1-555-0142"),
            Some("https://northstar.example.invalid"),
        )),
    );
    let render = branding.render_input();

    assert!(branding.is_opted_in());
    assert_eq!(render.organization(), Some("Northstar Research"));
    assert_eq!(render.logo_reference(), Some("logos/northstar.svg"));
    let contact = render.contact_block();
    assert_eq!(
        branding.render_report("Audit", "Verified inventory"),
        "Report: Audit\nSummary: Verified inventory\nOrganization: Northstar Research\nLogo reference: logos/northstar.svg\nContact name: Avery Chen\nContact email: avery.chen@example.invalid\nContact phone: +1-555-0142\nContact website: https://northstar.example.invalid"
    );
    assert!(contact.is_some());
    if let Some(present_contact) = contact {
        assert_eq!(present_contact.name(), Some("Avery Chen"));
        assert_eq!(present_contact.email(), Some("avery.chen@example.invalid"));
        assert_eq!(present_contact.phone(), Some("+1-555-0142"));
        assert_eq!(
            present_contact.website(),
            Some("https://northstar.example.invalid")
        );
    }
}

#[test]
fn opt_in_without_contact_fields_keeps_branding_without_an_empty_contact_block() {
    let without_details = Branding::new(
        true,
        Some("Northstar Research"),
        Some("logos/northstar.svg"),
        None,
    );
    let with_empty_details = Branding::new(
        true,
        Some("Northstar Research"),
        Some("logos/northstar.svg"),
        Some(ContactDetails::default()),
    );

    for branding in [&without_details, &with_empty_details] {
        let render = branding.render_input();
        assert!(branding.is_opted_in());
        assert_eq!(render.organization(), Some("Northstar Research"));
        assert_eq!(render.logo_reference(), Some("logos/northstar.svg"));
        assert!(render.contact_block().is_none());
    }
}

#[test]
fn default_and_opted_out_branding_cannot_produce_a_contact_block() {
    let default_branding = Branding::default();
    let default_render = default_branding.render_input();
    assert!(!default_branding.is_opted_in());
    assert_eq!(default_render.organization(), None);
    assert_eq!(default_render.logo_reference(), None);
    assert!(default_render.contact_block().is_none());
    assert!(default_branding.contact_block().is_none());

    let opted_out = Branding::new(
        false,
        Some("Northstar Research"),
        Some("logos/northstar.svg"),
        Some(ContactDetails::new(
            Some("Avery Chen"),
            Some("avery.chen@example.invalid"),
            Some("+1-555-0142"),
            Some("https://northstar.example.invalid"),
        )),
    );
    let rejected_render = opted_out.render_input();
    assert!(!opted_out.is_opted_in());
    assert_eq!(rejected_render.organization(), None);
    assert_eq!(rejected_render.logo_reference(), None);
    assert!(rejected_render.contact_block().is_none());
}

#[test]
fn report_consumer_rebuilds_disclosure_for_default_and_opt_in_recovery() {
    let accepted = Branding::new(
        true,
        Some("Northstar Research"),
        None,
        Some(ContactDetails::new(Some("Avery Chen"), None, None, None)),
    );
    let accepted_output = accepted.render_report("Audit", "Evidence reviewed");
    assert_eq!(
        accepted_output,
        "Report: Audit\nSummary: Evidence reviewed\nOrganization: Northstar Research\nContact name: Avery Chen"
    );
    for absent_label in [
        "Logo reference:",
        "Contact email:",
        "Contact phone:",
        "Contact website:",
    ] {
        assert!(!accepted_output.contains(absent_label));
    }

    let defaulted = Branding::default();
    let default_output = defaulted.render_report("Audit", "Evidence unknown");
    let empty_opt_in = Branding::new(true, None, None, Some(ContactDetails::default()));
    assert_eq!(
        empty_opt_in.render_report("Audit", "Evidence unknown"),
        "Report: Audit\nSummary: Evidence unknown"
    );
    assert_eq!(default_output, "Report: Audit\nSummary: Evidence unknown");
    assert!(!default_output.contains("Avery Chen"));

    let recovered = Branding::new(
        true,
        Some("Northstar Research"),
        None,
        Some(ContactDetails::new(Some("Avery Chen"), None, None, None)),
    );
    let recovered_output = recovered.render_report("Audit", "Evidence reviewed");
    assert_eq!(
        recovered_output,
        "Report: Audit\nSummary: Evidence reviewed\nOrganization: Northstar Research\nContact name: Avery Chen"
    );
    for absent_label in [
        "Logo reference:",
        "Contact email:",
        "Contact phone:",
        "Contact website:",
    ] {
        assert!(!recovered_output.contains(absent_label));
    }

    let opted_out = Branding::new(
        false,
        Some("Northstar Research"),
        None,
        Some(ContactDetails::new(Some("Avery Chen"), None, None, None)),
    );
    let opted_out_output = opted_out.render_report("Audit", "Evidence unknown");
    assert_eq!(opted_out_output, "Report: Audit\nSummary: Evidence unknown");
}

#[test]
fn empty_values_are_absent_and_rejection_after_success_has_no_stale_output() {
    let invalid_empty = Branding::new(
        true,
        Some(""),
        Some(""),
        Some(ContactDetails::new(Some(""), Some(""), Some(""), Some(""))),
    );
    let empty_render = invalid_empty.render_input();
    assert_eq!(empty_render.organization(), None);
    assert_eq!(empty_render.logo_reference(), None);
    assert!(empty_render.contact_block().is_none());

    let accepted = Branding::new(
        true,
        Some("Northstar Research"),
        Some("logos/northstar.svg"),
        Some(ContactDetails::new(
            None,
            Some("avery.chen@example.invalid"),
            None,
            None,
        )),
    );
    let accepted_email = accepted
        .render_input()
        .contact_block()
        .and_then(|contact| contact.email());
    assert_eq!(accepted_email, Some("avery.chen@example.invalid"));

    let rejected = Branding::new(
        false,
        Some("Different Organization"),
        Some("logos/different.svg"),
        Some(ContactDetails::new(
            None,
            Some("hidden@example.invalid"),
            None,
            None,
        )),
    );
    let rejected_render = rejected.render_input();
    assert_eq!(rejected_render.organization(), None);
    assert_eq!(rejected_render.logo_reference(), None);
    assert!(rejected_render.contact_block().is_none());
    assert!(rejected.contact_block().is_none());
    assert_eq!(accepted_email, Some("avery.chen@example.invalid"));
}

proptest! {
    #[test]
    fn renderer_contact_disclosure_is_explicit_opt_in(
        opted_in in any::<bool>(),
        name in prop::option::of("[a-zA-Z]{1,12}"),
        email in prop::option::of("[a-zA-Z]{1,12}@[a-zA-Z]{1,8}\\.invalid"),
        phone in prop::option::of("[0-9]{1,12}"),
        website in prop::option::of("https://[a-z]{1,10}\\.invalid"),
        empty_field in any::<bool>(),
    ) {
        let inner_name = if empty_field { Some(String::new()) } else { name };
        let inner_email = if empty_field { Some(String::new()) } else { email };
        let inner_phone = if empty_field { Some(String::new()) } else { phone };
        let inner_website = if empty_field { Some(String::new()) } else { website };
        let input_contact = ContactDetails::new(
            inner_name.as_deref(), inner_email.as_deref(), inner_phone.as_deref(), inner_website.as_deref(),
        );
        let branding = Branding::new(
            opted_in,
            Some("Example Org"),
            Some("brand.svg"),
            Some(input_contact),
        );
        let render = branding.render_input();
        prop_assert_eq!(render.organization(), opted_in.then_some("Example Org"));
        prop_assert_eq!(render.logo_reference(), opted_in.then_some("brand.svg"));
        let any_contact = inner_name.as_ref().is_some_and(|value| !value.is_empty())
            || inner_email.as_ref().is_some_and(|value| !value.is_empty())
            || inner_phone.as_ref().is_some_and(|value| !value.is_empty())
            || inner_website.as_ref().is_some_and(|value| !value.is_empty());
        prop_assert_eq!(render.contact_block().is_some(), opted_in && any_contact);
        if let Some(contact) = render.contact_block() {
            prop_assert_eq!(contact.name(), inner_name.as_deref().filter(|value| !value.is_empty()));
            prop_assert_eq!(contact.email(), inner_email.as_deref().filter(|value| !value.is_empty()));
            prop_assert_eq!(contact.phone(), inner_phone.as_deref().filter(|value| !value.is_empty()));
            prop_assert_eq!(contact.website(), inner_website.as_deref().filter(|value| !value.is_empty()));
        }
    }
}
