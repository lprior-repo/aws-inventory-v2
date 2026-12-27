service_policy! { "artifact";
    review {
        "CreateComplianceInquiry" => Requires(&["name", "inquiryContent"], "Create a new compliance inquiry."),
        "ExportComplianceInquiry" => Requires(&["complianceInquiryId"], "Export a compliance inquiry report."),
        "GetAccountSettings" => Output("accountSettings", "Get the account settings for Artifact."),
        "GetComplianceInquiryMetadata" => Requires(&["complianceInquiryId"], "Get the metadata for a single compliance inquiry."),
        "GetReport" => Requires(&["reportId", "termToken"], "Get the content for a single report."),
        "GetReportMetadata" => Requires(&["reportId"], "Get the metadata for a single report."),
        "GetTermForReport" => Requires(&["reportId"], "Get the Term content associated with a single report."),
        "ListComplianceInquiries" => Output("complianceInquiries", "List available compliance inquiries."),
        "ListComplianceInquiryQueries" => Requires(&["complianceInquiryId"], "List queries within a compliance inquiry."),
        "ListCustomerAgreements" => Output("customerAgreements", "List active customer-agreements applicable to calling identity."),
        "ListReportVersions" => Requires(&["reportId"], "List available report versions for a given report."),
        "ListReports" => Output("reports", "List available reports."),
        "ListTagsForResource" => Requires(&["resourceArn"], "List tags for a resource."),
        "PutAccountSettings" => Output("accountSettings", "Put the account settings for Artifact."),
        "PutComplianceInquiryFeedback" => Requires(&["complianceInquiryId", "rating"], "Submits feedback on a compliance inquiry response."),
        "TagResource" => Requires(&["resourceArn", "tags"], "Add tags to a resource."),
        "UntagResource" => Requires(&["resourceArn", "tagKeys"], "Remove tags from a resource."),
    }
}
