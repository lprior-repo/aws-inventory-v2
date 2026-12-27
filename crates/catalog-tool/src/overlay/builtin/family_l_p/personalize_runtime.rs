use crate::classes::DenyReason;

define_overlay! { "personalize-runtime";
    deny(DenyReason::Paid) => [GetActionRecommendations, GetPersonalizedRanking, GetRecommendations],
}
