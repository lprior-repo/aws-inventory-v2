use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "ListJobs",
            "The modeled US endpoints return jobs from all US Regions; regional persistence would misattribute and duplicate them. A geography-aware identity/scope contract is required.",
        ),
        (
            "GetSnowballUsage",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members SnowballLimit, SnowballsInUse. Pinned request/ownership contract: Returns information about the Snow Family service limit for your account, and also the number of Snow devices your account has in use. The default service limit for the number of Snow devices that you can have at one time is 1. If you want to increase your service limit, contact Amazon Web Services Support.",
        ),
        (
            "ListPickupLocations",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members Addresses, NextToken. Pinned request/ownership contract: A list of locations from which the customer can choose to pickup a device.",
        ),
    ],
    denied: &[
        (
            DenyReason::Mutating,
            &[
                "CancelCluster",
                "CancelJob",
                "CreateAddress",
                "CreateCluster",
                "CreateJob",
                "CreateLongTermPricing",
                "CreateReturnShippingLabel",
                "UpdateCluster",
                "UpdateJob",
                "UpdateJobShipmentState",
                "UpdateLongTermPricing",
            ],
        ),
        (DenyReason::Content, &["DescribeAddresses"]),
        (DenyReason::ReferenceData, &["ListCompatibleImages"]),
    ],
};
