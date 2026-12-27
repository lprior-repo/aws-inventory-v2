use super::rows::{BindingSpec, NEXT, Row};

pub(super) const ROWS: &[Row] = plans! {
    DescribeOrganization => "$", Key(&["OrganizationId"]),
        &[
            "OrganizationId", "Alias", "State", "DirectoryId", "DirectoryType", "DefaultMailDomain",
            "ErrorMessage", "ARN", "MigrationAdmin", "InteroperabilityEnabled",
        ], bindings: &[BindingSpec::same("OrganizationId", "ListOrganizations")];
    ListOrganizations => "OrganizationSummaries", Key(&["OrganizationId"]),
        &["OrganizationId", "Alias", "DefaultMailDomain", "ErrorMessage", "State"], tokens: NEXT,
        page_size: Some(100);
};
