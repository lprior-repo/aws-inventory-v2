use super::policy::Group;
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        AmendBenefitApplication, AssociateBenefitApplicationResource, CancelBenefitApplication,
        CreateBenefitApplication, DisassociateBenefitApplicationResource, RecallBenefitApplication,
        SubmitBenefitApplication, TagResource, UntagResource, UpdateBenefitApplication,
    ],
    defer("Benefit listing requires catalog selection not enumerated by the pinned model; application details contain customer business content.") => [
        GetBenefit, GetBenefitAllocation, GetBenefitApplication, ListBenefitAllocations,
        ListBenefitApplications, ListBenefits, ListTagsForResource,
    ],
};

define_overlay!("partnercentral-benefits", GROUPS, &[]);
