use super::support::{Review, decisions};
decisions! {
    "ListStagingAccounts" => Review::custom("Returns IDs for staging accounts associated with extended source servers, not inventory resources owned by the current account.", "Returns an array of staging accounts for existing extended source servers."),
}
