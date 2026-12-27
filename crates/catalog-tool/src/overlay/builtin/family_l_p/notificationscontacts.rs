use super::super::exclude_members;
use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        ActivateEmailContact, CreateEmailContact, DeleteEmailContact, SendActivationCode,
        TagResource, UntagResource,
    ],
    context("arn") => [ListTagsForResource],
};

const RESOURCES: &[Resource] = &[
    inventory!(Account "ListEmailContacts", "emailContacts", Id::Arn("arn"), LowerNext,
        &["arn", "name", "status"]),
    Resource {
        bindings: &[("arn", "ListEmailContacts", "arn")],
        ..inventory!(Account "GetEmailContact", "emailContact", Id::Arn("arn"), None,
            &["arn", "name", "status"])
    },
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    let mut service = compile("notificationscontacts", GROUPS, RESOURCES)?;
    exclude_members(&mut service, "GetEmailContact", &["emailContact.address"])?;
    exclude_members(
        &mut service,
        "ListEmailContacts",
        &["emailContacts.address"],
    )?;
    Ok(service)
}
