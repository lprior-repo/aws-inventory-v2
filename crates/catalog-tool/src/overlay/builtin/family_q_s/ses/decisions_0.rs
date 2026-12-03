use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "DescribeActiveReceiptRuleSet",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members Metadata, Rules. Pinned request/ownership contract: Returns the metadata and receipt rules for the receipt rule set that is currently active. For information about setting up receipt rule sets, see the Amazon SES Developer Guide . You can execute this operation no more than once per second.",
        ),
        (
            "GetAccountSendingEnabled",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members Enabled. Pinned request/ownership contract: Returns the email sending status of the Amazon SES account for the current Region. You can execute this operation no more than once per second.",
        ),
        (
            "GetSendQuota",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members Max24HourSend, MaxSendRate, SentLast24Hours. Pinned request/ownership contract: Provides the sending limits for the Amazon SES account. You can execute this operation no more than once per second.",
        ),
        (
            "GetSendStatistics",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members SendDataPoints. Pinned request/ownership contract: Provides sending statistics for the current Amazon Web Services Region. The result is a list of data points, representing the last two weeks of sending activity. Each data point in the list contains statistics for a 15-minute period of time. You can execute this operation no more than once per second.",
        ),
        (
            "ListVerifiedEmailAddresses",
            "Deprecated verified-email-only subset of ListIdentities; ListIdentities preserves email and domain identity inventory without silently dropping domain identities.",
        ),
    ],
    denied: &[
        (
            DenyReason::Mutating,
            &[
                "CloneReceiptRuleSet",
                "CreateConfigurationSet",
                "CreateConfigurationSetEventDestination",
                "CreateConfigurationSetTrackingOptions",
                "CreateCustomVerificationEmailTemplate",
                "CreateReceiptFilter",
                "CreateReceiptRule",
                "CreateReceiptRuleSet",
                "CreateTemplate",
                "DeleteConfigurationSet",
                "DeleteConfigurationSetEventDestination",
                "DeleteConfigurationSetTrackingOptions",
                "DeleteCustomVerificationEmailTemplate",
                "DeleteIdentity",
                "DeleteIdentityPolicy",
                "DeleteReceiptFilter",
                "DeleteReceiptRule",
                "DeleteReceiptRuleSet",
                "DeleteTemplate",
                "DeleteVerifiedEmailAddress",
                "PutConfigurationSetDeliveryOptions",
                "PutIdentityPolicy",
                "SendBounce",
                "SendBulkTemplatedEmail",
                "SendCustomVerificationEmail",
                "SendEmail",
                "SendRawEmail",
                "SendTemplatedEmail",
                "SetActiveReceiptRuleSet",
                "SetIdentityDkimEnabled",
                "SetIdentityFeedbackForwardingEnabled",
                "SetIdentityHeadersInNotificationsEnabled",
                "SetIdentityMailFromDomain",
                "SetIdentityNotificationTopic",
                "SetReceiptRulePosition",
                "TestRenderTemplate",
                "UpdateAccountSendingEnabled",
                "UpdateConfigurationSetEventDestination",
            ],
        ),
        (
            DenyReason::Content,
            &[
                "GetCustomVerificationEmailTemplate",
                "GetIdentityVerificationAttributes",
                "GetTemplate",
            ],
        ),
    ],
};
