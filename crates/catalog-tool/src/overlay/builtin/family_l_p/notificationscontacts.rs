use super::super::exclude_members;
use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "ActivateEmailContact",
            "CreateEmailContact",
            "DeleteEmailContact",
            "SendActivationCode",
            "TagResource",
            "UntagResource",
        ],
        DenyReason::Mutating,
    ),
    Group::context(&["ListTagsForResource"], "arn"),
];

const RESOURCES: &[Resource] = &[
    Resource::account_inventory(
        "ListEmailContacts",
        "emailContacts",
        Id::Arn("arn"),
        Some(("nextToken", "nextToken")),
        &["arn", "name", "status"],
        None,
    ),
    Resource {
        bindings: &[("arn", "ListEmailContacts", "arn")],
        ..Resource::account_inventory(
            "GetEmailContact",
            "emailContact",
            Id::Arn("arn"),
            None,
            &["arn", "name", "status"],
            None,
        )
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
