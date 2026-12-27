use super::rows::{NEXT, Row};

pub(super) const ROWS: &[Row] = &[
    Row::get_key(
        "DescribeOrganization",
        "$",
        &["OrganizationId"],
        &[
            "OrganizationId",
            "Alias",
            "State",
            "DirectoryId",
            "DirectoryType",
            "DefaultMailDomain",
            "ErrorMessage",
            "ARN",
            "MigrationAdmin",
            "InteroperabilityEnabled",
        ],
    )
    .same("OrganizationId", "ListOrganizations"),
    Row::list_key(
        "ListOrganizations",
        "OrganizationSummaries",
        &["OrganizationId"],
        NEXT,
        100,
        &[
            "OrganizationId",
            "Alias",
            "DefaultMailDomain",
            "ErrorMessage",
            "State",
        ],
    ),
];
