use super::rows::{FixedSpec, Row};
use crate::overlay::{NameError, OperationOverlay};

const ROWS: &[Row] = &[
    Row::arn(
        "ListProfiles",
        "ProfileSummaries",
        "ProfileArn",
        Some(("NextToken", "NextToken")),
        &[
            "ProfileArn",
            "ProfileVersion",
            "ProfileName",
            "ProfileDescription",
            "Owner",
        ],
    )
    .fixed(&[FixedSpec::String("ProfileOwnerType", "SELF")])
    .page(50),
    Row::arn(
        "ListReviewTemplates",
        "ReviewTemplates",
        "TemplateArn",
        Some(("NextToken", "NextToken")),
        &[
            "Description",
            "Owner",
            "TemplateArn",
            "TemplateName",
            "UpdateStatus",
        ],
    )
    .page(50),
    Row::arn(
        "ListWorkloads",
        "WorkloadSummaries",
        "WorkloadArn",
        Some(("NextToken", "NextToken")),
        &[
            "WorkloadId",
            "WorkloadArn",
            "WorkloadName",
            "Owner",
            "ImprovementStatus",
        ],
    )
    .page(50),
];

pub(super) fn plans() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    super::rows::compiled(ROWS)
}
