use super::support::{Review, decisions};
decisions! {
    "GetLifecyclePolicy" => Review::custom("Policy singleton enrichment shares identity with summary enumeration; no merge/enrichment policy is registered. Summary resource inventory remains callable.", "Gets detailed information about the specified lifecycle policy."),
}
