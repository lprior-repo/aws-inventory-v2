#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    pub(crate) open spec fn nonempty_text_model(value: Option<&str>) -> Option<&str> {
        match value {
            Some(text) if !text.is_empty() => Some(text),
            _ => None,
        }
    }

    pub(crate) open spec fn nonempty_text_present_model(value: Option<&str>) -> bool {
        match value {
            Some(text) => !text.is_empty(),
            None => false,
        }
    }

    pub(crate) open spec fn field_visible_model(opted_in: bool, field_present: bool) -> bool {
        opted_in && field_present
    }

    pub(crate) open spec fn visible_text_model(
        opted_in: bool,
        field: Option<&str>,
    ) -> Option<&str> {
        if opted_in { nonempty_text_model(field) } else { None }
    }

    pub(crate) open spec fn contact_fields_visible_model(
        opted_in: bool,
        name_present: bool,
        email_present: bool,
        phone_present: bool,
        website_present: bool,
    ) -> bool {
        opted_in && (name_present || email_present || phone_present || website_present)
    }

    pub(crate) open spec fn contact_block_visible_model(
        opted_in: bool,
        name: Option<&str>,
        email: Option<&str>,
        phone: Option<&str>,
        website: Option<&str>,
    ) -> bool {
        opted_in && (nonempty_text_model(name).is_some()
            || nonempty_text_model(email).is_some()
            || nonempty_text_model(phone).is_some()
            || nonempty_text_model(website).is_some())
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(nonempty => ensures nonempty == !text.is_empty(),))]
pub(crate) fn nonempty_text_value(text: &str) -> bool {
    !text.is_empty()
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == nonempty_text_present_model(value),
    result.is_some() ==> result.unwrap()@ == value.unwrap()@,
))]
pub(crate) fn nonempty_text(value: Option<&str>) -> Option<&str> {
    match value {
        Some(text) if nonempty_text_value(text) => Some(text),
        _ => None,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(opted_in: bool, field_present: bool) -> bool[opted_in && field_present]))]
#[cfg_attr(inventory_verus, verus_spec(visible => ensures
    visible == field_visible_model(opted_in, field_present),
))]
pub(crate) fn field_visible(opted_in: bool, field_present: bool) -> bool {
    opted_in && field_present
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(
    opted_in: bool,
    name_present: bool,
    email_present: bool,
    phone_present: bool,
    website_present: bool,
) -> bool[opted_in && (name_present || email_present || phone_present || website_present)]))]
#[cfg_attr(inventory_verus, verus_spec(visible => ensures
    visible == contact_fields_visible_model(
        opted_in, name_present, email_present, phone_present, website_present,
    ),
))]
pub(crate) fn contact_fields_visible(
    opted_in: bool,
    name_present: bool,
    email_present: bool,
    phone_present: bool,
    website_present: bool,
) -> bool {
    opted_in && (name_present || email_present || phone_present || website_present)
}

#[cfg(inventory_verus)]
verus! {
    proof fn field_visibility_requires_explicit_opt_in(opted_in: bool, field_present: bool)
        ensures
            field_visible_model(opted_in, field_present) == (opted_in && field_present),
            !opted_in ==> !field_visible_model(opted_in, field_present),
            !field_present ==> !field_visible_model(opted_in, field_present),
    {
    }

    proof fn text_visibility_preserves_opted_in_value(opted_in: bool, field: Option<&str>)
        ensures
            visible_text_model(opted_in, field).is_some() == match field {
                Some(text) => opted_in && !text.is_empty(),
                None => false,
            },
            visible_text_model(opted_in, field).is_some() ==> visible_text_model(opted_in, field).unwrap()@ == field.unwrap()@,
            !opted_in ==> visible_text_model(opted_in, field).is_none(),
    {
    }
}
