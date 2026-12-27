use super::policy::{Id, Resource};
use crate::classes::DenyReason;

define_overlay! { "notificationscontacts", &[
    inventory!(Account "ListEmailContacts", "emailContacts", Id::Arn("arn"), LowerNext,
        &["arn", "name", "status"], exclude: &["emailContacts.address"]),
    inventory!(Account "GetEmailContact", "emailContact", Id::Arn("arn"), None,
        &["arn", "name", "status"], bindings: &[("arn", "ListEmailContacts", "arn")],
        exclude: &["emailContact.address"]),
];
    deny(DenyReason::Mutating) => [
        ActivateEmailContact, CreateEmailContact, DeleteEmailContact, SendActivationCode,
        TagResource, UntagResource,
    ],
    context("arn") => [ListTagsForResource],
}
