use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        reviewed_missing_binding(
            "CreateComplianceInquiry",
            &["name", "inquiryContent"],
            "Create a new compliance inquiry.",
        ),
        reviewed_missing_binding(
            "ExportComplianceInquiry",
            &["complianceInquiryId"],
            "Export a compliance inquiry report.",
        ),
        (
            "GetAccountSettings",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is accountSettings; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Get the account settings for Artifact.",
            ),
        ),
        reviewed_missing_binding(
            "GetComplianceInquiryMetadata",
            &["complianceInquiryId"],
            "Get the metadata for a single compliance inquiry.",
        ),
        reviewed_missing_binding(
            "GetReport",
            &["reportId", "termToken"],
            "Get the content for a single report.",
        ),
        (
            "GetReportMetadata",
            deferred_missing_binding(&["reportId"], "Get the metadata for a single report."),
        ),
        reviewed_missing_binding(
            "GetTermForReport",
            &["reportId"],
            "Get the Term content associated with a single report.",
        ),
        (
            "ListComplianceInquiries",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is complianceInquiries; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: List available compliance inquiries.",
            ),
        ),
        reviewed_missing_binding(
            "ListComplianceInquiryQueries",
            &["complianceInquiryId"],
            "List queries within a compliance inquiry.",
        ),
        (
            "ListCustomerAgreements",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is customerAgreements; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: List active customer-agreements applicable to calling identity.",
            ),
        ),
        reviewed_missing_binding(
            "ListReportVersions",
            &["reportId"],
            "List available report versions for a given report.",
        ),
        (
            "ListReports",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is reports; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: List available reports.",
            ),
        ),
        (
            "ListTagsForResource",
            deferred_missing_binding(&["resourceArn"], "List tags for a resource."),
        ),
        (
            "PutAccountSettings",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is accountSettings; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Put the account settings for Artifact.",
            ),
        ),
        reviewed_missing_binding(
            "PutComplianceInquiryFeedback",
            &["complianceInquiryId", "rating"],
            "Submits feedback on a compliance inquiry response.",
        ),
        (
            "TagResource",
            deferred_missing_binding(&["resourceArn", "tags"], "Add tags to a resource."),
        ),
        (
            "UntagResource",
            deferred_missing_binding(&["resourceArn", "tagKeys"], "Remove tags from a resource."),
        ),
    ])
}
