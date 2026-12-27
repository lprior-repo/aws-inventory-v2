use super::support::{Review, decisions};
decisions! {
    "GetAccountSettings" => Review::summary("Returns the number of unmetered iOS or unmetered Android devices that have been purchased by the account."),
    "GetOfferingStatus" => Review::summary("Gets the current status and future status of all offerings purchased by an AWS account."),
    "ListDevices" => Review::custom("Returns the public Device Farm device catalog, which is managed reference data rather than account-owned inventory.", "Gets information about unique device types."),
}
