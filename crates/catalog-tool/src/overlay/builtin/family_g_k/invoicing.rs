use super::policy;

reviewed_service! {
    "invoicing", vec![
        (
            "ListInvoiceUnits",
            policy::scoped_listing(
                "InvoiceUnits",
                policy::arn("InvoiceUnitArn")?,
                &policy::NEXT,
                crate::overlay::Scope::Account,
                &["InvoiceUnitArn"],
            )?,
        ),
        (
            "ListProcurementPortalPreferences",
            policy::scoped_listing(
                "ProcurementPortalPreferences",
                policy::arn("ProcurementPortalPreferenceArn")?,
                &policy::NEXT,
                crate::overlay::Scope::Account,
                &["ProcurementPortalPreferenceArn", "AwsAccountId", "Selector"],
            )?,
        ),
    ];
    defer "Account-scoped invoice-unit definitions and procurement preference summaries are approved. Full selectors contain only invoice-unit ARN and seller IDs; summary fields carry no shared secrets or invoice documents. Procurement details, PDFs, financial content and provider portal/supplier reference lists remain unapproved; mutations and validations stay denied. ListInvoiceSummaries is billing/invoice history, not owned inventory. ListProcurementPortalSuppliers requires PortalIdentifier from deferred ListProcurementPortals, and supplier results are procurement-provider reference data. ListProcurementPortals enumerates provider reference data, not account-owned resources." => [
        BatchGetInvoiceProfile GetInvoicePDF GetInvoiceUnit GetProcurementPortalPreference
        ListInvoiceSummaries ListProcurementPortalSuppliers ListProcurementPortals ListTagsForResource
    ];
    Mutating => [
        CreateInvoiceUnit CreateProcurementPortalPreference DeleteInvoiceUnit
        DeleteProcurementPortalPreference PutProcurementPortalPreference SendProcurementPortalValidation
        TagResource UntagResource UpdateInvoiceUnit UpdateProcurementPortalPreferenceStatus
        VerifyProcurementPortalValidation
    ];
}
