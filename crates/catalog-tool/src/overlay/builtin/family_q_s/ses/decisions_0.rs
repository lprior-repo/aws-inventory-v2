use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "DescribeActiveReceiptRuleSet",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members Metadata, Rules. Pinned request/ownership contract: Returns the metadata and receipt rules for the receipt rule set that is currently active. For information about setting up receipt rule sets, see the Amazon SES Developer Guide . You can execute this operation no more than once per second.",
        ),
        (
            "DescribeConfigurationSet",
            "Required selectors ConfigurationSetName are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members ConfigurationSet, EventDestinations, TrackingOptions, DeliveryOptions, ReputationOptions. Pinned purpose: Returns the details of the specified configuration set. For information about using configuration sets, see the Amazon SES Developer Guide . You can execute this operation no more than once per second.",
        ),
        (
            "DescribeReceiptRule",
            "Required selectors RuleSetName, RuleName are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members Rule. Pinned purpose: Returns the details of the specified receipt rule. For information about setting up receipt rules, see the Amazon SES Developer Guide . You can execute this operation no more than once per second.",
        ),
        (
            "DescribeReceiptRuleSet",
            "Required selectors RuleSetName are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members Metadata, Rules. Pinned purpose: Returns the details of the specified receipt rule set. For information about managing receipt rule sets, see the Amazon SES Developer Guide . You can execute this operation no more than once per second.",
        ),
        (
            "GetAccountSendingEnabled",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members Enabled. Pinned request/ownership contract: Returns the email sending status of the Amazon SES account for the current Region. You can execute this operation no more than once per second.",
        ),
        (
            "GetIdentityDkimAttributes",
            "Required selectors Identities are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members DkimAttributes. Pinned purpose: Returns the current status of Easy DKIM signing for an entity. For domain name identities, this operation also returns the DKIM tokens that are required for Easy DKIM signing, and whether Amazon SES has successfully verified that these tokens have be",
        ),
        (
            "GetIdentityMailFromDomainAttributes",
            "Required selectors Identities are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members MailFromDomainAttributes. Pinned purpose: Returns the custom MAIL FROM attributes for a list of identities (email addresses : domains). This operation is throttled at one request per second and can only get custom MAIL FROM attributes for up to 100 identities at a time.",
        ),
        (
            "GetIdentityNotificationAttributes",
            "Required selectors Identities are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members NotificationAttributes. Pinned purpose: Given a list of verified identities (email addresses and/or domains), returns a structure describing identity notification attributes. This operation is throttled at one request per second and can only get notification attributes for up to 100 identi",
        ),
        (
            "GetIdentityPolicies",
            "Required selectors Identity, PolicyNames are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members Policies. Pinned purpose: Returns the requested sending authorization policies for the given identity (an email address or a domain). The policies are returned as a map of policy names to policy contents. You can retrieve a maximum of 20 policies at a time. This operation is ",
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
            "ListIdentityPolicies",
            "Required selectors Identity are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members PolicyNames. Pinned purpose: Returns a list of sending authorization policies that are attached to the given identity (an email address or a domain). This operation returns only a list. To get the actual policy content, use GetIdentityPolicies . This operation is for the identit",
        ),
        (
            "ListVerifiedEmailAddresses",
            "Deprecated verified-email-only subset of ListIdentities; ListIdentities preserves email and domain identity inventory without silently dropping domain identities.",
        ),
        (
            "ReorderReceiptRuleSet",
            "Required selectors RuleSetName, RuleNames are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members . Pinned purpose: Reorders the receipt rules within a receipt rule set. All of the rules in the rule set must be represented in this request. That is, it is error if the reorder request doesn't explicitly position all of the rules. For information about managing recei",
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
