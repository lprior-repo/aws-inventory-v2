#[path = "branding/decision.rs"]
mod decision;

#[cfg(inventory_verus)]
use vstd::prelude::*;

fn append_report_field(output: &mut String, label: &str, value: Option<&str>) {
    let Some(present_value) = value else {
        return;
    };
    if !output.is_empty() {
        output.push('\n');
    }
    output.push_str(label);
    output.push_str(": ");
    for character in present_value.chars() {
        push_report_character(output, character);
    }
}

fn push_report_character(output: &mut String, character: char) {
    match character {
        '\\' => output.push_str("\\\\"),
        '\n' => output.push_str("\\n"),
        '\r' => output.push_str("\\r"),
        '\t' => output.push_str("\\t"),
        inner_character
            if inner_character.is_control()
                || matches!(inner_character, '\u{2028}' | '\u{2029}') =>
        {
            output.extend(inner_character.escape_unicode());
        }
        matched_character => output.push(matched_character),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(name_present: bool, email_present: bool, phone_present: bool, website_present: bool))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ContactDetails<'a> {
    #[cfg_attr(flux, flux::field(Option<&'a str>[name_present]))]
    name: Option<&'a str>,
    #[cfg_attr(flux, flux::field(Option<&'a str>[email_present]))]
    email: Option<&'a str>,
    #[cfg_attr(flux, flux::field(Option<&'a str>[phone_present]))]
    phone: Option<&'a str>,
    #[cfg_attr(flux, flux::field(Option<&'a str>[website_present]))]
    website: Option<&'a str>,
}

impl<'a> ContactDetails<'a> {
    #[must_use]
    pub fn new(
        name: Option<&'a str>,
        email: Option<&'a str>,
        phone: Option<&'a str>,
        website: Option<&'a str>,
    ) -> Self {
        Self {
            name: decision::nonempty_text(name),
            email: decision::nonempty_text(email),
            phone: decision::nonempty_text(phone),
            website: decision::nonempty_text(website),
        }
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(value => ensures value == self.name,))]
    #[cfg_attr(flux, flux::sig(fn(self: &ContactDetails<'a>[@details]) -> Option<&'a str>[details.name_present]))]
    #[must_use]
    pub fn name(&self) -> Option<&'a str> {
        self.name
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(value => ensures value == self.email,))]
    #[cfg_attr(flux, flux::sig(fn(self: &ContactDetails<'a>[@details]) -> Option<&'a str>[details.email_present]))]
    #[must_use]
    pub fn email(&self) -> Option<&'a str> {
        self.email
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(value => ensures value == self.phone,))]
    #[cfg_attr(flux, flux::sig(fn(self: &ContactDetails<'a>[@details]) -> Option<&'a str>[details.phone_present]))]
    #[must_use]
    pub fn phone(&self) -> Option<&'a str> {
        self.phone
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(value => ensures value == self.website,))]
    #[cfg_attr(flux, flux::sig(fn(self: &ContactDetails<'a>[@details]) -> Option<&'a str>[details.website_present]))]
    #[must_use]
    pub fn website(&self) -> Option<&'a str> {
        self.website
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(opted_in: bool, organization_present: bool, logo_present: bool, contact_present: bool))]
#[cfg_attr(
    flux,
    flux::invariant(!organization_present || opted_in)
)]
#[cfg_attr(
    flux,
    flux::invariant(!logo_present || opted_in)
)]
#[cfg_attr(
    flux,
    flux::invariant(!contact_present || opted_in)
)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Branding<'a> {
    #[cfg_attr(flux, flux::field(bool[opted_in]))]
    opted_in: bool,
    #[cfg_attr(flux, flux::field(Option<&'a str>[organization_present]))]
    organization: Option<&'a str>,
    #[cfg_attr(flux, flux::field(Option<&'a str>[logo_present]))]
    logo_reference: Option<&'a str>,
    #[cfg_attr(flux, flux::field(Option<ContactDetails<'a>>[contact_present]))]
    contact_details: Option<ContactDetails<'a>>,
}

impl<'a> Branding<'a> {
    #[must_use]
    pub fn new(
        opted_in: bool,
        organization: Option<&'a str>,
        logo_reference: Option<&'a str>,
        contact_details: Option<ContactDetails<'a>>,
    ) -> Self {
        let inner_contact_details = match contact_details {
            Some(details)
                if decision::contact_fields_visible(
                    opted_in,
                    details.name().is_some(),
                    details.email().is_some(),
                    details.phone().is_some(),
                    details.website().is_some(),
                ) =>
            {
                Some(details)
            }
            _ => None,
        };
        let inner_organization = decision::nonempty_text(organization);
        let inner_logo_reference = decision::nonempty_text(logo_reference);
        Self {
            opted_in,
            organization: if decision::field_visible(opted_in, inner_organization.is_some()) {
                inner_organization
            } else {
                None
            },
            logo_reference: if decision::field_visible(opted_in, inner_logo_reference.is_some()) {
                inner_logo_reference
            } else {
                None
            },
            contact_details: if decision::field_visible(opted_in, inner_contact_details.is_some()) {
                inner_contact_details
            } else {
                None
            },
        }
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(value => ensures value == self.opted_in,))]
    #[cfg_attr(flux, flux::sig(fn(self: &Branding<'a>[@branding]) -> bool[branding.opted_in]))]
    #[must_use]
    pub fn is_opted_in(&self) -> bool {
        self.opted_in
    }

    #[must_use]
    pub fn render_input(&self) -> BrandingRenderInput<'a> {
        BrandingRenderInput {
            organization: if decision::field_visible(self.opted_in, self.organization.is_some()) {
                self.organization
            } else {
                None
            },
            logo_reference: if decision::field_visible(self.opted_in, self.logo_reference.is_some())
            {
                self.logo_reference
            } else {
                None
            },
            contact_block: match self.contact_details {
                Some(details)
                    if decision::contact_fields_visible(
                        self.opted_in,
                        details.name().is_some(),
                        details.email().is_some(),
                        details.phone().is_some(),
                        details.website().is_some(),
                    ) =>
                {
                    Some(details)
                }
                _ => None,
            },
        }
    }

    #[must_use]
    pub fn render_report(&self, title: &str, summary: &str) -> String {
        self.render_input().report_text(title, summary)
    }

    #[must_use]
    pub fn organization(&self) -> Option<&'a str> {
        self.render_input().organization()
    }

    #[must_use]
    pub fn logo_reference(&self) -> Option<&'a str> {
        self.render_input().logo_reference()
    }

    #[must_use]
    pub fn contact_block(&self) -> Option<ContactDetails<'a>> {
        self.render_input().contact_block()
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(organization_present: bool, logo_present: bool, contact_present: bool))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BrandingRenderInput<'a> {
    #[cfg_attr(flux, flux::field(Option<&'a str>[organization_present]))]
    organization: Option<&'a str>,
    #[cfg_attr(flux, flux::field(Option<&'a str>[logo_present]))]
    logo_reference: Option<&'a str>,
    #[cfg_attr(flux, flux::field(Option<ContactDetails<'a>>[contact_present]))]
    contact_block: Option<ContactDetails<'a>>,
}

impl<'a> BrandingRenderInput<'a> {
    #[must_use]
    pub fn report_text(&self, title: &str, summary: &str) -> String {
        let mut output = String::new();
        append_report_field(&mut output, "Report", Some(title));
        append_report_field(&mut output, "Summary", Some(summary));
        append_report_field(&mut output, "Organization", self.organization);
        append_report_field(&mut output, "Logo reference", self.logo_reference);
        if let Some(contact) = self.contact_block {
            append_report_field(&mut output, "Contact name", contact.name());
            append_report_field(&mut output, "Contact email", contact.email());
            append_report_field(&mut output, "Contact phone", contact.phone());
            append_report_field(&mut output, "Contact website", contact.website());
        }
        output
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(value => ensures value == self.organization,))]
    #[must_use]
    pub fn organization(&self) -> Option<&'a str> {
        self.organization
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(value => ensures value == self.logo_reference,))]
    #[must_use]
    pub fn logo_reference(&self) -> Option<&'a str> {
        self.logo_reference
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(value => ensures value == self.contact_block,))]
    #[must_use]
    pub fn contact_block(&self) -> Option<ContactDetails<'a>> {
        self.contact_block
    }
}

#[cfg(test)]
mod tests {
    use super::{Branding, ContactDetails};

    #[test]
    fn branding_fields_preserve_visible_text_without_injecting_lines() {
        let contact = ContactDetails::new(Some("A\u{2028}B\u{2029}C"), None, None, None);
        let branding = Branding::new(
            true,
            Some("Café \"A\" & 'B'\\HQ\t東京"),
            None,
            Some(contact),
        );
        assert_eq!(
            branding.render_report("Audit\0\x1b", "Results\x7f\u{80}\u{85}\u{9f}"),
            concat!(
                r"Report: Audit\u{0}\u{1b}",
                "\n",
                r"Summary: Results\u{7f}\u{80}\u{85}\u{9f}",
                "\n",
                r#"Organization: Café "A" & 'B'\\HQ\t東京"#,
                "\n",
                r"Contact name: A\u{2028}B\u{2029}C",
            )
        );
    }

    #[test]
    fn literal_escape_sequences_are_distinct_from_control_characters() {
        let branding = Branding::default();
        for (control, literal) in [
            ("\n", r"\n"),
            ("\r", r"\r"),
            ("\t", r"\t"),
            ("\0", r"\u{0}"),
            ("\u{2028}", r"\u{2028}"),
        ] {
            let actual = branding.render_report("Demo", control);
            let escaped = branding.render_report("Demo", literal);
            assert_eq!(actual, format!("Report: Demo\nSummary: {literal}"));
            assert_eq!(escaped, format!("Report: Demo\nSummary: \\{literal}"));
            assert_ne!(actual, escaped);
        }
    }
}
