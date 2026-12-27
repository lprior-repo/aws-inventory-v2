use super::support::{Review, decisions};
decisions! {
    "UpdateSubscriptionsToEventBridge" => Review::summary("Migrates 10 active and enabled Amazon SNS subscriptions at a time and converts them to corresponding Amazon EventBridge rules."),
}
