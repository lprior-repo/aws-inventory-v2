use super::rows::{FixedSpec, NEXT, Row};

pub(super) const ROWS: &[Row] = plans! {
    ListProfiles => "ProfileSummaries", Arn("ProfileArn"),
        &["ProfileArn", "ProfileVersion", "ProfileName", "ProfileDescription", "Owner"], tokens: NEXT,
        page_size: Some(50), fixed: Some(FixedSpec::String("ProfileOwnerType", "SELF"));
    ListReviewTemplates => "ReviewTemplates", Arn("TemplateArn"),
        &["Description", "Owner", "TemplateArn", "TemplateName", "UpdateStatus"], tokens: NEXT,
        page_size: Some(50);
    ListWorkloads => "WorkloadSummaries", Arn("WorkloadArn"),
        &["WorkloadId", "WorkloadArn", "WorkloadName", "Owner", "ImprovementStatus"], tokens: NEXT,
        page_size: Some(50);
};
