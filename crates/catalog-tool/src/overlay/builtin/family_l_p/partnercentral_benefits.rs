use crate::classes::DenyReason;

define_overlay! { "partnercentral-benefits";
    deny(DenyReason::Mutating) => [
        AmendBenefitApplication, AssociateBenefitApplicationResource, CancelBenefitApplication,
        CreateBenefitApplication, DisassociateBenefitApplicationResource, RecallBenefitApplication,
        SubmitBenefitApplication, TagResource, UntagResource, UpdateBenefitApplication,
    ],
    defer("Benefit listing requires catalog selection not enumerated by the pinned model; application details contain customer business content.") => [
        GetBenefit, GetBenefitAllocation, GetBenefitApplication, ListBenefitAllocations,
        ListBenefitApplications, ListBenefits, ListTagsForResource,
    ],
}
