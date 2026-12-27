use super::policy;
use crate::overlay::{MemberPath, MissingSelected, RowPredicate, RowValueType};

reviewed_service! {
    "ivs", {
        let mut stream_keys = policy::tagged_bound_listing(
            "streamKeys",
            policy::arn("arn")?,
            policy::NEXT_LOWER,
            ("channelArn", "ListChannels", "arn"),
            "tags",
            &["arn", "channelArn"],
        )?;
        stream_keys
            .row_policy
            .assertions
            .push(RowPredicate::SelectedRequestEquals {
                selected: MemberPath::selected("channelArn")?,
                request: MemberPath::selected("channelArn")?,
                value_type: RowValueType::String,
                missing: MissingSelected::AllowAbsent,
            });
        let approved = vec![
            (
                "ListChannels",
                policy::tagged_listing("channels", policy::NEXT_LOWER, &["arn"])?,
            ),
            (
                "ListRecordingConfigurations",
                policy::tagged_listing("recordingConfigurations", policy::NEXT_LOWER, &["arn"])?,
            ),
            (
                "ListPlaybackKeyPairs",
                policy::tagged_listing("keyPairs", policy::NEXT_LOWER, &["arn"])?,
            ),
            (
                "ListPlaybackRestrictionPolicies",
                policy::tagged_listing("playbackRestrictionPolicies", policy::NEXT_LOWER, &["arn"])?,
            ),
            (
                "ListAdConfigurations",
                policy::tagged_listing(
                    "adConfigurations",
                    policy::NEXT_LOWER,
                    &[
                        "arn",
                        "name",
                        "postRollConfiguration.enabled",
                        "postRollConfiguration.durationSeconds",
                    ],
                )?,
            ),
            (
                "ListFailoverSlateConfigurations",
                policy::tagged_listing(
                    "failoverSlateConfigurations",
                    policy::NEXT_LOWER,
                    &[
                        "arn",
                        "name",
                        "activationThresholdSeconds",
                        "minSlateDisplaySeconds",
                        "maxSlateDisplaySeconds",
                        "state",
                    ],
                )?,
            ),
            ("ListStreamKeys", stream_keys),
        ];
        approved
    };
    defer "Channel/configuration/key-pair summaries are metadata. Unfiltered ad and failover-slate summaries enumerate account-owned regional metadata; nested ad configuration contains only a MediaTailor ARN and post-roll enabled/duration, and failover slate contains state/threshold/durations without media content. Channel details include SRT passphrase and stream-key reads return ingest credentials; these calls are denied in full. Session content and remaining families are not approved." => [
        GetAdConfiguration GetFailoverSlateConfiguration GetPlaybackKeyPair GetPlaybackRestrictionPolicy
        GetRecordingConfiguration GetStream ListStreamSessions ListStreams ListTagsForResource
    ];
    Mutating => [
        BatchStartViewerSessionRevocation CreateAdConfiguration CreateChannel
        CreateFailoverSlateConfiguration CreatePlaybackRestrictionPolicy CreateRecordingConfiguration
        CreateStreamKey DeleteAdConfiguration DeleteChannel DeleteFailoverSlateConfiguration
        DeletePlaybackKeyPair DeletePlaybackRestrictionPolicy DeleteRecordingConfiguration
        DeleteStreamKey ImportPlaybackKeyPair InsertAdBreak PutMetadata StartViewerSessionRevocation
        StopStream TagResource UntagResource UpdateAdConfiguration UpdateChannel
        UpdateFailoverSlateConfiguration UpdatePlaybackRestrictionPolicy
    ];
    Secret => [
        BatchGetChannel BatchGetStreamKey GetChannel GetStreamKey GetStreamSession
    ];
}
