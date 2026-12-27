use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "GetAccountInformation",
            OperationOverlay {
                queryable: vec![path("AccountId")?],
                ..read(
                    "$",
                    Identity::Key(vec![path("AccountId")?]),
                    Scope::Account,
                    Paginator::None,
                )?
            },
        ),
        (
            "GetGovCloudAccountInformation",
            OperationOverlay {
                queryable: vec![path("GovCloudAccountId")?],
                ..read(
                    "$",
                    Identity::Key(vec![path("GovCloudAccountId")?]),
                    Scope::Account,
                    Paginator::None,
                )?
            },
        ),
        (
            "ListRegions",
            OperationOverlay {
                queryable: vec![path("RegionName")?],
                ..read(
                    "Regions",
                    Identity::Key(vec![path("RegionName")?]),
                    Scope::Account,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
    ])
}

reviewed_deferrals! {
    "AcceptPrimaryEmailUpdate" => Requires(&["AccountId", "PrimaryEmail", "Otp"], "Accepts the request that originated from StartPrimaryEmailUpdate to update the primary email address (also known as the root user email address) for the specified account."),
    "DeleteAlternateContact" => Requires(&["AlternateContactType"], "Deletes the specified alternate contact from an Amazon Web Services account. For complete details about how to use the alternate contact operations, see Update the alternate contacts for your Amazon Web Services account . Before…"),
    "DisableRegion" => Requires(&["RegionName"], "Disables (opts-out) a particular Region for an account. The act of disabling a Region will remove all IAM access to any resources that reside in that Region."),
    "EnableRegion" => Requires(&["RegionName"], "Enables (opts-in) a particular Region for an account."),
    "GetAlternateContact" => Requires(&["AlternateContactType"], "Retrieves the specified alternate contact attached to an Amazon Web Services account. For complete details about how to use the alternate contact operations, see Update the alternate contacts for your Amazon Web Services account…"),
    "GetContactInformation" => Output("ContactInformation, VerificationStatus", "Retrieves the primary contact information of an Amazon Web Services account. For complete details about how to use the primary contact operations, see Update the primary contact for your Amazon Web Services account ."),
    "GetPrimaryEmail" => Requires(&["AccountId"], "Retrieves the primary email address for the specified account."),
    "GetPrimaryEmailUpdateStatus" => Output("Status, UpdatedAt", "Retrieves the status of the most recent primary email update for the specified account. For complete details about how to update the primary email address, see Update the primary email address for your AWS account ."),
    "GetRegionOptStatus" => Requires(&["RegionName"], "Retrieves the opt-in status of a particular Region."),
    "PutAccountName" => Requires(&["AccountName"], "Updates the account name of the specified account. To use this API, IAM principals must have the account:PutAccountName IAM permission."),
    "PutAlternateContact" => Requires(&["Name", "Title", "EmailAddress", "PhoneNumber", "AlternateContactType"], "Modifies the specified alternate contact attached to an Amazon Web Services account. For complete details about how to use the alternate contact operations, see Update the alternate contacts for your Amazon Web Services account .…"),
    "PutContactInformation" => Requires(&["ContactInformation"], "Updates the primary contact information of an Amazon Web Services account. For complete details about how to use the primary contact operations, see Update the primary contact for your Amazon Web Services account ."),
    "SendPhoneNumberVerification" => Output("Status", "Sends a one-time passcode to the phone number in the primary contact information of an Amazon Web Services account. Use VerifyPhoneNumber to submit the passcode and complete the verification. For complete details about how to use…"),
    "StartPrimaryEmailUpdate" => Requires(&["AccountId", "PrimaryEmail"], "Starts the process to update the primary email address for the specified account."),
    "VerifyPhoneNumber" => Requires(&["Otp"], "Verifies the phone number in the primary contact information of an Amazon Web Services account by submitting the one-time passcode that SendPhoneNumberVerification sent to that phone number. For complete details about how to use…"),
}
