use super::policy::{Group, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "AmendBenefitApplication",
            "AssociateBenefitApplicationResource",
            "CancelBenefitApplication",
            "CreateBenefitApplication",
            "DisassociateBenefitApplicationResource",
            "RecallBenefitApplication",
            "SubmitBenefitApplication",
            "TagResource",
            "UntagResource",
            "UpdateBenefitApplication",
        ],
        DenyReason::Mutating,
    ),
    Group::defer(
        &[
            "GetBenefit",
            "GetBenefitAllocation",
            "GetBenefitApplication",
            "ListBenefitAllocations",
            "ListBenefitApplications",
            "ListBenefits",
            "ListTagsForResource",
        ],
        "Benefit listing requires catalog selection not enumerated by the pinned model; application details contain customer business content.",
    ),
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("partnercentral-benefits", GROUPS, &[])
}
