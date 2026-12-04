use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "GetContactReachabilityStatus",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members domainName, status. Pinned request/ownership contract: For operations that require confirmation that the email address for the registrant contact is valid, such as registering a new domain, this operation returns information about whether the registrant contact has responded. If you want us to resend the email, use the ResendContactReachabilityEmail operation.",
        ),
        (
            "ListDomains",
            "route-53-domains has fixed control-plane routing (us-east-1), while the pinned endpoint rules are parameterized by Region and Account/HomeRegion uses caller home. Requires service-specific fixed routing; regional fan-out would misstate scope or fail.",
        ),
        (
            "ListOperations",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members Operations, NextPageMarker. Pinned request/ownership contract: Returns information about all of the operations that return an operation ID and that have ever been performed on domains that were registered by the current account. This command runs only in the us-east-1 Region.",
        ),
        (
            "ListTagsForDomain",
            "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: DomainName. Pinned purpose: This operation returns all of the tags that are associated with the specified domain. All tag operations are eventually consistent; subsequent operations might not immediately represent all issued operations.",
        ),
        (
            "ResendContactReachabilityEmail",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members domainName, emailAddress, isAlreadyVerified. Pinned request/ownership contract: For operations that require confirmation that the email address for the registrant contact is valid, such as registering a new domain, this operation resends the confirmation email to the current email address for the registrant contact.",
        ),
        (
            "ViewBilling",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members NextPageMarker, BillingRecords. Pinned request/ownership contract: Returns all the domain-related billing records for the current Amazon Web Services account for a specified period",
        ),
    ],
    denied: &[
        (
            DenyReason::Mutating,
            &[
                "AcceptDomainTransferFromAnotherAwsAccount",
                "AssociateDelegationSignerToDomain",
                "CancelDomainTransferToAnotherAwsAccount",
                "DeleteDomain",
                "DeleteTagsForDomain",
                "DisableDomainAutoRenew",
                "DisableDomainTransferLock",
                "DisassociateDelegationSignerFromDomain",
                "EnableDomainAutoRenew",
                "EnableDomainTransferLock",
                "RegisterDomain",
                "RejectDomainTransferFromAnotherAwsAccount",
                "RestoreDomain",
                "UpdateDomainContact",
                "UpdateDomainContactPrivacy",
                "UpdateDomainNameservers",
                "UpdateTagsForDomain",
            ],
        ),
        (DenyReason::ReferenceData, &["ListPrices"]),
        (DenyReason::Content, &["RetrieveDomainAuthCode"]),
        (DenyReason::Secret, &["TransferDomainToAnotherAwsAccount"]),
    ],
};
