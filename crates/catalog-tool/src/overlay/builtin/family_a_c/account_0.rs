use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "AcceptPrimaryEmailUpdate",
            deferred_missing_binding(
                &["AccountId", "PrimaryEmail", "Otp"],
                "Accepts the request that originated from StartPrimaryEmailUpdate to update the primary email address (also known as the root user email address) for the specified account.",
            ),
        ),
        (
            "DeleteAlternateContact",
            deferred_missing_binding(
                &["AlternateContactType"],
                "Deletes the specified alternate contact from an Amazon Web Services account. For complete details about how to use the alternate contact operations, see Update the alternate contacts for your Amazon Web Services account . Before…",
            ),
        ),
        (
            "DisableRegion",
            deferred_missing_binding(
                &["RegionName"],
                "Disables (opts-out) a particular Region for an account. The act of disabling a Region will remove all IAM access to any resources that reside in that Region.",
            ),
        ),
        (
            "EnableRegion",
            deferred_missing_binding(
                &["RegionName"],
                "Enables (opts-in) a particular Region for an account.",
            ),
        ),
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
            "GetAlternateContact",
            deferred_missing_binding(
                &["AlternateContactType"],
                "Retrieves the specified alternate contact attached to an Amazon Web Services account. For complete details about how to use the alternate contact operations, see Update the alternate contacts for your Amazon Web Services account…",
            ),
        ),
        (
            "GetContactInformation",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is ContactInformation, VerificationStatus; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Retrieves the primary contact information of an Amazon Web Services account. For complete details about how to use the primary contact operations, see Update the primary contact for your Amazon Web Services account .",
            ),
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
            "GetPrimaryEmail",
            deferred_missing_binding(
                &["AccountId"],
                "Retrieves the primary email address for the specified account.",
            ),
        ),
        (
            "GetPrimaryEmailUpdateStatus",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is Status, UpdatedAt; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Retrieves the status of the most recent primary email update for the specified account. For complete details about how to update the primary email address, see Update the primary email address for your AWS account .",
            ),
        ),
        (
            "GetRegionOptStatus",
            deferred_missing_binding(
                &["RegionName"],
                "Retrieves the opt-in status of a particular Region.",
            ),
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
        (
            "PutAccountName",
            deferred_missing_binding(
                &["AccountName"],
                "Updates the account name of the specified account. To use this API, IAM principals must have the account:PutAccountName IAM permission.",
            ),
        ),
        (
            "PutAlternateContact",
            deferred_missing_binding(
                &[
                    "Name",
                    "Title",
                    "EmailAddress",
                    "PhoneNumber",
                    "AlternateContactType",
                ],
                "Modifies the specified alternate contact attached to an Amazon Web Services account. For complete details about how to use the alternate contact operations, see Update the alternate contacts for your Amazon Web Services account .…",
            ),
        ),
        (
            "PutContactInformation",
            deferred_missing_binding(
                &["ContactInformation"],
                "Updates the primary contact information of an Amazon Web Services account. For complete details about how to use the primary contact operations, see Update the primary contact for your Amazon Web Services account .",
            ),
        ),
        (
            "SendPhoneNumberVerification",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is Status; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Sends a one-time passcode to the phone number in the primary contact information of an Amazon Web Services account. Use VerifyPhoneNumber to submit the passcode and complete the verification. For complete details about how to use…",
            ),
        ),
        (
            "StartPrimaryEmailUpdate",
            deferred_missing_binding(
                &["AccountId", "PrimaryEmail"],
                "Starts the process to update the primary email address for the specified account.",
            ),
        ),
        (
            "VerifyPhoneNumber",
            deferred_missing_binding(
                &["Otp"],
                "Verifies the phone number in the primary contact information of an Amazon Web Services account by submitting the one-time passcode that SendPhoneNumberVerification sent to that phone number. For complete details about how to use…",
            ),
        ),
    ])
}
