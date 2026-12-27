use super::support::{Review, decisions};
decisions! {
    "ListTargetsByRule" => Review::custom("Targets.Id is unique only within its rule; response lacks the rule and bus identity. Runtime cannot include bound input in selected-item identity; Target.Arn alone is not association identity.", "Lists the targets assigned to the specified rule."),
}
