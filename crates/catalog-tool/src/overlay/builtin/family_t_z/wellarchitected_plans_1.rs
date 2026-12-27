use super::rows::{NEXT, Row};

pub(super) const ROWS: &[Row] = &[
    Row::list_arn(
        "ListProfiles",
        "ProfileSummaries",
        "ProfileArn",
        NEXT,
        50,
        &[
            "ProfileArn",
            "ProfileVersion",
            "ProfileName",
            "ProfileDescription",
            "Owner",
        ],
    )
    .fixed_string("ProfileOwnerType", "SELF"),
    Row::list_arn(
        "ListReviewTemplates",
        "ReviewTemplates",
        "TemplateArn",
        NEXT,
        50,
        &[
            "Description",
            "Owner",
            "TemplateArn",
            "TemplateName",
            "UpdateStatus",
        ],
    ),
    Row::list_arn(
        "ListWorkloads",
        "WorkloadSummaries",
        "WorkloadArn",
        NEXT,
        50,
        &[
            "WorkloadId",
            "WorkloadArn",
            "WorkloadName",
            "Owner",
            "ImprovementStatus",
        ],
    ),
];
