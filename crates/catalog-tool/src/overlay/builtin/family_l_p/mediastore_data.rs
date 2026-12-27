use super::policy::{Group, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(&["DeleteObject", "PutObject"], DenyReason::Mutating),
    Group::deny(
        &["DescribeObject", "GetObject", "ListItems"],
        DenyReason::Content,
    ),
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("mediastore-data", GROUPS, &[])
}
