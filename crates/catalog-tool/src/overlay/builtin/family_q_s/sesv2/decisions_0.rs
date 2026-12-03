use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "GetAccount",
            "Account sending configuration has no immutable resource identifier in its output. Current identity grammar cannot use the implicit request account as a singleton key.",
        ),
        (
            "GetDeliverabilityDashboardOptions",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members DashboardEnabled, SubscriptionExpiryDate, AccountStatus, ActiveSubscribedDomains, PendingExpirationSubscribedDomains. Pinned request/ownership contract: Retrieve information about the status of the Deliverability dashboard for your account. When the Deliverability dashboard is enabled, you gain access to reputation, deliverability, and other metrics for the domains that you use to send email. You also gain the ability to perform predictive inbox placement tests. When you use the Deliverability dashboard, you pay a monthly subscription charge, in addition to any other fees that you accrue by using",
        ),
    ],
    denied: &[
        (
            DenyReason::Mutating,
            &[
                "AssociateEmailIdentityCertificate",
                "CancelExportJob",
                "CreateConfigurationSet",
                "CreateConfigurationSetEventDestination",
                "CreateContact",
                "CreateContactList",
                "CreateCustomVerificationEmailTemplate",
                "CreateDedicatedIpPool",
                "CreateDeliverabilityTestReport",
                "CreateEmailIdentity",
                "CreateEmailIdentityPolicy",
                "CreateEmailTemplate",
                "CreateExportJob",
                "CreateImportJob",
                "CreateMultiRegionEndpoint",
                "CreateTenant",
                "CreateTenantResourceAssociation",
                "DeleteConfigurationSet",
                "DeleteConfigurationSetEventDestination",
                "DeleteContact",
                "DeleteContactList",
                "DeleteCustomVerificationEmailTemplate",
                "DeleteDedicatedIpPool",
                "DeleteEmailIdentity",
                "DeleteEmailIdentityPolicy",
                "DeleteEmailTemplate",
                "DeleteMultiRegionEndpoint",
                "DeleteSuppressedDestination",
                "DeleteTenant",
                "DeleteTenantResourceAssociation",
                "DisassociateEmailIdentityCertificate",
            ],
        ),
        (
            DenyReason::Content,
            &[
                "GetContact",
                "GetCustomVerificationEmailTemplate",
                "GetEmailTemplate",
                "GetMessageInsights",
                "GetSuppressedDestination",
            ],
        ),
    ],
};
