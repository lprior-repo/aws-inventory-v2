use super::rows::{BindingSpec, Row};
use crate::overlay::{NameError, OperationOverlay};

const ROWS: &[Row] = &[
    Row::key(
        "DescribeOrganization",
        "$",
        &["OrganizationId"],
        None,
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
    .bind(&[BindingSpec::From(
        "OrganizationId",
        "ListOrganizations",
        "OrganizationId",
    )]),
    Row::key(
        "ListOrganizations",
        "OrganizationSummaries",
        &["OrganizationId"],
        Some(("NextToken", "NextToken")),
        &[
            "OrganizationId",
            "Alias",
            "DefaultMailDomain",
            "ErrorMessage",
            "State",
        ],
    )
    .page(100),
];

pub(super) fn plans() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    super::rows::compiled(ROWS)
}
