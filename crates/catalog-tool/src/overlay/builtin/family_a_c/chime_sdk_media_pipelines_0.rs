use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "CreateMediaCapturePipeline",
            deferred_missing_binding(
                &["SourceType", "SourceArn", "SinkType", "SinkArn"],
                "Creates a media pipeline.",
            ),
        ),
        (
            "CreateMediaConcatenationPipeline",
            deferred_missing_binding(
                &["Sources", "Sinks"],
                "Creates a media concatenation pipeline.",
            ),
        ),
        (
            "CreateMediaInsightsPipeline",
            deferred_missing_binding(
                &["MediaInsightsPipelineConfigurationArn"],
                "Creates a media insights pipeline.",
            ),
        ),
        (
            "CreateMediaInsightsPipelineConfiguration",
            deferred_missing_binding(
                &[
                    "MediaInsightsPipelineConfigurationName",
                    "ResourceAccessRoleArn",
                    "Elements",
                ],
                "A structure that contains the static configurations for a media insights pipeline.",
            ),
        ),
        (
            "CreateMediaLiveConnectorPipeline",
            deferred_missing_binding(
                &["Sources", "Sinks"],
                "Creates a media live connector pipeline in an Amazon Chime SDK meeting.",
            ),
        ),
        (
            "CreateMediaPipelineKinesisVideoStreamPool",
            deferred_missing_binding(
                &["StreamConfiguration", "PoolName"],
                "Creates an Amazon Kinesis Video Stream pool for use with media stream pipelines. If a meeting uses an opt-in Region as its MediaRegion , the KVS stream must be in that same Region. For example, if a meeting uses the af-south-1…",
            ),
        ),
        (
            "CreateMediaStreamPipeline",
            deferred_missing_binding(&["Sources", "Sinks"], "Creates a streaming media pipeline."),
        ),
        (
            "DeleteMediaCapturePipeline",
            deferred_missing_binding(&["MediaPipelineId"], "Deletes the media pipeline."),
        ),
        (
            "DeleteMediaInsightsPipelineConfiguration",
            deferred_missing_binding(
                &["Identifier"],
                "Deletes the specified configuration settings.",
            ),
        ),
        (
            "DeleteMediaPipeline",
            deferred_missing_binding(&["MediaPipelineId"], "Deletes the media pipeline."),
        ),
        (
            "DeleteMediaPipelineKinesisVideoStreamPool",
            deferred_missing_binding(
                &["Identifier"],
                "Deletes an Amazon Kinesis Video Stream pool.",
            ),
        ),
        (
            "GetMediaCapturePipeline",
            deferred_missing_binding(&["MediaPipelineId"], "Gets an existing media pipeline."),
        ),
        (
            "GetMediaInsightsPipelineConfiguration",
            deferred_missing_binding(
                &["Identifier"],
                "Gets the configuration settings for a media insights pipeline.",
            ),
        ),
        (
            "GetMediaPipeline",
            deferred_missing_binding(&["MediaPipelineId"], "Gets an existing media pipeline."),
        ),
        (
            "GetMediaPipelineKinesisVideoStreamPool",
            deferred_missing_binding(&["Identifier"], "Gets an Kinesis video stream pool."),
        ),
        (
            "GetSpeakerSearchTask",
            deferred_missing_binding(
                &["Identifier", "SpeakerSearchTaskId"],
                "Retrieves the details of the specified speaker search task.",
            ),
        ),
        (
            "GetVoiceToneAnalysisTask",
            deferred_missing_binding(
                &["Identifier", "VoiceToneAnalysisTaskId"],
                "Retrieves the details of a voice tone analysis task.",
            ),
        ),
        (
            "ListMediaCapturePipelines",
            OperationOverlay {
                queryable: vec![path("MediaPipelineArn")?],
                ..read(
                    "MediaCapturePipelines",
                    Identity::Arn(path("MediaPipelineArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListMediaInsightsPipelineConfigurations",
            OperationOverlay {
                queryable: vec![path("MediaInsightsPipelineConfigurationArn")?],
                ..read(
                    "MediaInsightsPipelineConfigurations",
                    Identity::Arn(path("MediaInsightsPipelineConfigurationArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListMediaPipelineKinesisVideoStreamPools",
            OperationOverlay {
                queryable: vec![path("PoolArn")?],
                ..read(
                    "KinesisVideoStreamPools",
                    Identity::Arn(path("PoolArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListMediaPipelines",
            OperationOverlay {
                queryable: vec![path("MediaPipelineArn")?],
                ..read(
                    "MediaPipelines",
                    Identity::Arn(path("MediaPipelineArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListTagsForResource",
            deferred_missing_binding(
                &["ResourceARN"],
                "Lists the tags available for a media pipeline.",
            ),
        ),
        (
            "StartSpeakerSearchTask",
            deferred_missing_binding(
                &["Identifier", "VoiceProfileDomainArn"],
                "Starts a speaker search task. Before starting any speaker search tasks, you must provide all notices and obtain all consents from the speaker as required under applicable privacy and biometrics laws, and as required under the AWS…",
            ),
        ),
        (
            "StartVoiceToneAnalysisTask",
            deferred_missing_binding(
                &["Identifier", "LanguageCode"],
                "Starts a voice tone analysis task. For more information about voice tone analysis, see Using Amazon Chime SDK voice analytics in the Amazon Chime SDK Developer Guide . Before starting any voice tone analysis tasks, you must…",
            ),
        ),
        (
            "StopSpeakerSearchTask",
            deferred_missing_binding(
                &["Identifier", "SpeakerSearchTaskId"],
                "Stops a speaker search task.",
            ),
        ),
        (
            "StopVoiceToneAnalysisTask",
            deferred_missing_binding(
                &["Identifier", "VoiceToneAnalysisTaskId"],
                "Stops a voice tone analysis task.",
            ),
        ),
        (
            "TagResource",
            deferred_missing_binding(
                &["ResourceARN", "Tags"],
                "The ARN of the media pipeline that you want to tag. Consists of the pipeline's endpoint region, resource ID, and pipeline ID.",
            ),
        ),
        (
            "UntagResource",
            deferred_missing_binding(
                &["ResourceARN", "TagKeys"],
                "Removes any tags from a media pipeline.",
            ),
        ),
        (
            "UpdateMediaInsightsPipelineConfiguration",
            deferred_missing_binding(
                &["Identifier", "ResourceAccessRoleArn", "Elements"],
                "Updates the media insights pipeline's configuration settings.",
            ),
        ),
        (
            "UpdateMediaInsightsPipelineStatus",
            deferred_missing_binding(
                &["Identifier", "UpdateStatus"],
                "Updates the status of a media insights pipeline.",
            ),
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![(
        "UpdateMediaPipelineKinesisVideoStreamPool",
        deferred_missing_binding(
            &["Identifier"],
            "Updates an Amazon Kinesis Video Stream pool in a media pipeline.",
        ),
    )])
}
