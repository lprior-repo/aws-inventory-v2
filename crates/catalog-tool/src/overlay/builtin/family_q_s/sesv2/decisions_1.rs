use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "GetTenant",
            "Required selectors TenantName are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members Tenant. Pinned purpose: Get information about a specific tenant, including the tenant's name, ID, ARN, creation timestamp, tags, sending status, and suppression attributes.",
        ),
        (
            "ListDomainDeliverabilityCampaigns",
            "Required selectors StartDate, EndDate, SubscribedDomain are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members DomainDeliverabilityCampaigns, NextToken. Pinned purpose: Retrieve deliverability data for all the campaigns that used a specific domain to send email during a specified time range. This data is available for a domain only if you enabled the Deliverability dashboard for the domain.",
        ),
        (
            "ListResourceTenants",
            "Required selectors ResourceArn are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members ResourceTenants, NextToken. Pinned purpose: List all tenants associated with a specific resource. This operation returns a list of tenants that are associated with the specified resource. This is useful for understanding which tenants are currently using a particular resource such as an email ",
        ),
        (
            "ListTagsForResource",
            "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: ResourceArn. Pinned purpose: Retrieve a list of the tags (keys and values) that are associated with a specified resource. A tag is a label that you optionally define and associate with a resource. Each tag consists of a required tag key and an optional associated tag value . A tag key is a general label that acts as a category ",
        ),
        (
            "ListTenantResources",
            "Required selectors TenantName are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members TenantResources, NextToken. Pinned purpose: List all resources associated with a specific tenant. This operation returns a list of resources (email identities, configuration sets, or email templates) that are associated with the specified tenant. You can optionally filter the results by resour",
        ),
    ],
    denied: &[
        (
            DenyReason::Content,
            &["ListContacts", "ListSuppressedDestinations"],
        ),
        (
            DenyReason::Mutating,
            &[
                "PutAccountDedicatedIpWarmupAttributes",
                "PutAccountDetails",
                "PutAccountPricingAttributes",
                "PutAccountSendingAttributes",
                "PutAccountSuppressionAttributes",
                "PutAccountVdmAttributes",
                "PutConfigurationSetArchivingOptions",
                "PutConfigurationSetDeliveryOptions",
                "PutConfigurationSetReputationOptions",
                "PutConfigurationSetSendingOptions",
                "PutConfigurationSetSuppressionOptions",
                "PutConfigurationSetTrackingOptions",
                "PutConfigurationSetVdmOptions",
                "PutDedicatedIpInPool",
                "PutDedicatedIpPoolScalingAttributes",
                "PutDedicatedIpWarmupAttributes",
                "PutDeliverabilityDashboardOption",
                "PutEmailIdentityConfigurationSetAttributes",
                "PutEmailIdentityDkimAttributes",
                "PutEmailIdentityDkimSigningAttributes",
                "PutEmailIdentityFeedbackAttributes",
                "PutEmailIdentityMailFromAttributes",
                "PutSuppressedDestination",
                "PutTenantSuppressionAttributes",
                "SendBulkEmail",
                "SendCustomVerificationEmail",
                "SendEmail",
                "TagResource",
                "TestRenderEmailTemplate",
                "UntagResource",
                "UpdateConfigurationSet",
                "UpdateConfigurationSetEventDestination",
                "UpdateContact",
                "UpdateContactList",
                "UpdateCustomVerificationEmailTemplate",
                "UpdateEmailIdentityPolicy",
                "UpdateEmailTemplate",
                "UpdateReputationEntityCustomerManagedStatus",
                "UpdateReputationEntityPolicy",
                "PutAccountDeliveryAttributes",
            ],
        ),
    ],
};
