use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "CreateComplianceInquiry",
            deferred_missing_binding(
                &["name", "inquiryContent"],
                "Create a new compliance inquiry.",
            ),
        ),
        (
            "ExportComplianceInquiry",
            deferred_missing_binding(
                &["complianceInquiryId"],
                "Export a compliance inquiry report.",
            ),
        ),
        (
            "GetAccountSettings",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is accountSettings; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Get the account settings for Artifact.",
            ),
        ),
        (
            "GetComplianceInquiryMetadata",
            deferred_missing_binding(
                &["complianceInquiryId"],
                "Get the metadata for a single compliance inquiry.",
            ),
        ),
        (
            "GetReport",
            deferred_missing_binding(
                &["reportId", "termToken"],
                "Get the content for a single report.",
            ),
        ),
        (
            "GetReportMetadata",
            deferred_missing_binding(&["reportId"], "Get the metadata for a single report."),
        ),
        (
            "GetTermForReport",
            deferred_missing_binding(
                &["reportId"],
                "Get the Term content associated with a single report.",
            ),
        ),
        (
            "ListComplianceInquiries",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is complianceInquiries; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: List available compliance inquiries.",
            ),
        ),
        (
            "ListComplianceInquiryQueries",
            deferred_missing_binding(
                &["complianceInquiryId"],
                "List queries within a compliance inquiry.",
            ),
        ),
        (
            "ListCustomerAgreements",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is customerAgreements; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: List active customer-agreements applicable to calling identity.",
            ),
        ),
        (
            "ListReportVersions",
            deferred_missing_binding(
                &["reportId"],
                "List available report versions for a given report.",
            ),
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
        (
            "PutComplianceInquiryFeedback",
            deferred_missing_binding(
                &["complianceInquiryId", "rating"],
                "Submits feedback on a compliance inquiry response.",
            ),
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
