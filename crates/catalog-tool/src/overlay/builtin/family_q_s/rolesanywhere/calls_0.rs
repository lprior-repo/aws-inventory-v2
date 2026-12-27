use super::super::construction::{Inventory, arn};

pub(super) const CALLS: &[Inventory] = &[
    arn("ListCrls", "crls", "crlArn").lower(),
    arn("ListProfiles", "profiles", "profileArn").lower(),
    arn("ListTrustAnchors", "trustAnchors", "trustAnchorArn").lower(),
    arn("ListSubjects", "subjects", "subjectArn").lower(),
];
