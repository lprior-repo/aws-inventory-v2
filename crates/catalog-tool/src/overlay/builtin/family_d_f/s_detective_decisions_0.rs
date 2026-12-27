use super::support::{Review, decisions};
decisions! {
    "CreateGraph" => Review::summary("Creates a new behavior graph for the calling account, and sets that account as the administrator account."),
    "DisableOrganizationAdminAccount" => Review::summary("Removes the Detective administrator account in the current Region."),
}
