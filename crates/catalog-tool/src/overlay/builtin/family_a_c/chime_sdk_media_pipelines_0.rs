use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        reviewed_missing_binding(
            "CreateMediaCapturePipeline",
            &["SourceType", "SourceArn", "SinkType", "SinkArn"],
            "Creates a media pipeline.",
        ),
        reviewed_missing_binding(
            "CreateMediaConcatenationPipeline",
            &["Sources", "Sinks"],
            "Creates a media concatenation pipeline.",
        ),
        reviewed_missing_binding(
            "CreateMediaInsightsPipeline",
            &["MediaInsightsPipelineConfigurationArn"],
            "Creates a media insights pipeline.",
        ),
        reviewed_missing_binding(
            "CreateMediaInsightsPipelineConfiguration",
            &[
                "MediaInsightsPipelineConfigurationName",
                "ResourceAccessRoleArn",
                "Elements",
            ],
            "A structure that contains the static configurations for a media insights pipeline.",
        ),
        reviewed_missing_binding(
            "CreateMediaLiveConnectorPipeline",
            &["Sources", "Sinks"],
            "Creates a media live connector pipeline in an Amazon Chime SDK meeting.",
        ),
        reviewed_missing_binding(
            "CreateMediaPipelineKinesisVideoStreamPool",
            &["StreamConfiguration", "PoolName"],
            "Creates an Amazon Kinesis Video Stream pool for use with media stream pipelines. If a meeting uses an opt-in Region as its MediaRegion , the KVS stream must be in that same Region. For example, if a meeting uses the af-south-1…",
        ),
        (
            "CreateMediaStreamPipeline",
            deferred_missing_binding(&["Sources", "Sinks"], "Creates a streaming media pipeline."),
        ),
        (
            "DeleteMediaCapturePipeline",
            deferred_missing_binding(&["MediaPipelineId"], "Deletes the media pipeline."),
        ),
        reviewed_missing_binding(
            "DeleteMediaInsightsPipelineConfiguration",
            &["Identifier"],
            "Deletes the specified configuration settings.",
        ),
        (
            "DeleteMediaPipeline",
            deferred_missing_binding(&["MediaPipelineId"], "Deletes the media pipeline."),
        ),
        reviewed_missing_binding(
            "DeleteMediaPipelineKinesisVideoStreamPool",
            &["Identifier"],
            "Deletes an Amazon Kinesis Video Stream pool.",
        ),
        (
            "GetMediaCapturePipeline",
            deferred_missing_binding(&["MediaPipelineId"], "Gets an existing media pipeline."),
        ),
        reviewed_missing_binding(
            "GetMediaInsightsPipelineConfiguration",
            &["Identifier"],
            "Gets the configuration settings for a media insights pipeline.",
        ),
        (
            "GetMediaPipeline",
            deferred_missing_binding(&["MediaPipelineId"], "Gets an existing media pipeline."),
        ),
        (
            "GetMediaPipelineKinesisVideoStreamPool",
            deferred_missing_binding(&["Identifier"], "Gets an Kinesis video stream pool."),
        ),
        reviewed_missing_binding(
            "GetSpeakerSearchTask",
            &["Identifier", "SpeakerSearchTaskId"],
            "Retrieves the details of the specified speaker search task.",
        ),
        reviewed_missing_binding(
            "GetVoiceToneAnalysisTask",
            &["Identifier", "VoiceToneAnalysisTaskId"],
            "Retrieves the details of a voice tone analysis task.",
        ),
        (
            "ListMediaCapturePipelines",
            OperationOverlay {
                queryable: vec![path("MediaPipelineArn")?],
                ..super::regional_arn(
                    "MediaCapturePipelines",
                    "MediaPipelineArn",
                    Some(("NextToken", "NextToken")),
                )?
            },
        ),
        (
            "ListMediaInsightsPipelineConfigurations",
            OperationOverlay {
                queryable: vec![path("MediaInsightsPipelineConfigurationArn")?],
                ..super::regional_arn(
                    "MediaInsightsPipelineConfigurations",
                    "MediaInsightsPipelineConfigurationArn",
                    Some(("NextToken", "NextToken")),
                )?
            },
        ),
        (
            "ListMediaPipelineKinesisVideoStreamPools",
            OperationOverlay {
                queryable: vec![path("PoolArn")?],
                ..super::regional_arn(
                    "KinesisVideoStreamPools",
                    "PoolArn",
                    Some(("NextToken", "NextToken")),
                )?
            },
        ),
        (
            "ListMediaPipelines",
            OperationOverlay {
                queryable: vec![path("MediaPipelineArn")?],
                ..super::regional_arn(
                    "MediaPipelines",
                    "MediaPipelineArn",
                    Some(("NextToken", "NextToken")),
                )?
            },
        ),
        reviewed_missing_binding(
            "ListTagsForResource",
            &["ResourceARN"],
            "Lists the tags available for a media pipeline.",
        ),
        reviewed_missing_binding(
            "StartSpeakerSearchTask",
            &["Identifier", "VoiceProfileDomainArn"],
            "Starts a speaker search task. Before starting any speaker search tasks, you must provide all notices and obtain all consents from the speaker as required under applicable privacy and biometrics laws, and as required under the AWS…",
        ),
        reviewed_missing_binding(
            "StartVoiceToneAnalysisTask",
            &["Identifier", "LanguageCode"],
            "Starts a voice tone analysis task. For more information about voice tone analysis, see Using Amazon Chime SDK voice analytics in the Amazon Chime SDK Developer Guide . Before starting any voice tone analysis tasks, you must…",
        ),
        reviewed_missing_binding(
            "StopSpeakerSearchTask",
            &["Identifier", "SpeakerSearchTaskId"],
            "Stops a speaker search task.",
        ),
        reviewed_missing_binding(
            "StopVoiceToneAnalysisTask",
            &["Identifier", "VoiceToneAnalysisTaskId"],
            "Stops a voice tone analysis task.",
        ),
        reviewed_missing_binding(
            "TagResource",
            &["ResourceARN", "Tags"],
            "The ARN of the media pipeline that you want to tag. Consists of the pipeline's endpoint region, resource ID, and pipeline ID.",
        ),
        reviewed_missing_binding(
            "UntagResource",
            &["ResourceARN", "TagKeys"],
            "Removes any tags from a media pipeline.",
        ),
        reviewed_missing_binding(
            "UpdateMediaInsightsPipelineConfiguration",
            &["Identifier", "ResourceAccessRoleArn", "Elements"],
            "Updates the media insights pipeline's configuration settings.",
        ),
        reviewed_missing_binding(
            "UpdateMediaInsightsPipelineStatus",
            &["Identifier", "UpdateStatus"],
            "Updates the status of a media insights pipeline.",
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
