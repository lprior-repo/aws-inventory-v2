use super::policy::Group;
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            AmendBenefitApplication,
            AssociateBenefitApplicationResource,
            CancelBenefitApplication,
            CreateBenefitApplication,
            DisassociateBenefitApplicationResource,
            RecallBenefitApplication,
            SubmitBenefitApplication,
            TagResource,
            UntagResource,
            UpdateBenefitApplication
        ],
        DenyReason::Mutating,
    ),
    Group::defer(
        ops![
            GetBenefit,
            GetBenefitAllocation,
            GetBenefitApplication,
            ListBenefitAllocations,
            ListBenefitApplications,
            ListBenefits,
            ListTagsForResource
        ],
        "Benefit listing requires catalog selection not enumerated by the pinned model; application details contain customer business content.",
    ),
];

define_overlay!("partnercentral-benefits", GROUPS, &[]);
