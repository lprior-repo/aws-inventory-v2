use super::super::construction::Inventory;

pub(super) const CALLS: &[Inventory] = &[
    Inventory::arn("ListCrls", "crls", "crlArn", Inventory::LOWER_NEXT_REGION),
    Inventory::arn(
        "ListProfiles",
        "profiles",
        "profileArn",
        Inventory::LOWER_NEXT_REGION,
    ),
    Inventory::arn(
        "ListTrustAnchors",
        "trustAnchors",
        "trustAnchorArn",
        Inventory::LOWER_NEXT_REGION,
    ),
    Inventory::arn(
        "ListSubjects",
        "subjects",
        "subjectArn",
        Inventory::LOWER_NEXT_REGION,
    ),
];
