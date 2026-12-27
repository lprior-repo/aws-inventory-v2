use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        arn_listing(
            "ListMediaCapturePipelines",
            "MediaCapturePipelines",
            "MediaPipelineArn",
            "NextToken",
        )?,
        arn_listing(
            "ListMediaInsightsPipelineConfigurations",
            "MediaInsightsPipelineConfigurations",
            "MediaInsightsPipelineConfigurationArn",
            "NextToken",
        )?,
        arn_listing(
            "ListMediaPipelineKinesisVideoStreamPools",
            "KinesisVideoStreamPools",
            "PoolArn",
            "NextToken",
        )?,
        arn_listing(
            "ListMediaPipelines",
            "MediaPipelines",
            "MediaPipelineArn",
            "NextToken",
        )?,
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

reviewed_deferrals! {
    "CreateMediaCapturePipeline" => Requires(&["SourceType", "SourceArn", "SinkType", "SinkArn"], "Creates a media pipeline."),
    "CreateMediaConcatenationPipeline" => Requires(&["Sources", "Sinks"], "Creates a media concatenation pipeline."),
    "CreateMediaInsightsPipeline" => Requires(&["MediaInsightsPipelineConfigurationArn"], "Creates a media insights pipeline."),
    "CreateMediaInsightsPipelineConfiguration" => Requires(&["MediaInsightsPipelineConfigurationName", "ResourceAccessRoleArn", "Elements"], "A structure that contains the static configurations for a media insights pipeline."),
    "CreateMediaLiveConnectorPipeline" => Requires(&["Sources", "Sinks"], "Creates a media live connector pipeline in an Amazon Chime SDK meeting."),
    "CreateMediaPipelineKinesisVideoStreamPool" => Requires(&["StreamConfiguration", "PoolName"], "Creates an Amazon Kinesis Video Stream pool for use with media stream pipelines. If a meeting uses an opt-in Region as its MediaRegion , the KVS stream must be in that same Region. For example, if a meeting uses the af-south-1…"),
    "CreateMediaStreamPipeline" => Requires(&["Sources", "Sinks"], "Creates a streaming media pipeline."),
    "DeleteMediaCapturePipeline" => Requires(&["MediaPipelineId"], "Deletes the media pipeline."),
    "DeleteMediaInsightsPipelineConfiguration" => Requires(&["Identifier"], "Deletes the specified configuration settings."),
    "DeleteMediaPipeline" => Requires(&["MediaPipelineId"], "Deletes the media pipeline."),
    "DeleteMediaPipelineKinesisVideoStreamPool" => Requires(&["Identifier"], "Deletes an Amazon Kinesis Video Stream pool."),
    "GetMediaCapturePipeline" => Requires(&["MediaPipelineId"], "Gets an existing media pipeline."),
    "GetMediaInsightsPipelineConfiguration" => Requires(&["Identifier"], "Gets the configuration settings for a media insights pipeline."),
    "GetMediaPipeline" => Requires(&["MediaPipelineId"], "Gets an existing media pipeline."),
    "GetMediaPipelineKinesisVideoStreamPool" => Requires(&["Identifier"], "Gets an Kinesis video stream pool."),
    "GetSpeakerSearchTask" => Requires(&["Identifier", "SpeakerSearchTaskId"], "Retrieves the details of the specified speaker search task."),
    "GetVoiceToneAnalysisTask" => Requires(&["Identifier", "VoiceToneAnalysisTaskId"], "Retrieves the details of a voice tone analysis task."),
    "ListTagsForResource" => Requires(&["ResourceARN"], "Lists the tags available for a media pipeline."),
    "StartSpeakerSearchTask" => Requires(&["Identifier", "VoiceProfileDomainArn"], "Starts a speaker search task. Before starting any speaker search tasks, you must provide all notices and obtain all consents from the speaker as required under applicable privacy and biometrics laws, and as required under the AWS…"),
    "StartVoiceToneAnalysisTask" => Requires(&["Identifier", "LanguageCode"], "Starts a voice tone analysis task. For more information about voice tone analysis, see Using Amazon Chime SDK voice analytics in the Amazon Chime SDK Developer Guide . Before starting any voice tone analysis tasks, you must…"),
    "StopSpeakerSearchTask" => Requires(&["Identifier", "SpeakerSearchTaskId"], "Stops a speaker search task."),
    "StopVoiceToneAnalysisTask" => Requires(&["Identifier", "VoiceToneAnalysisTaskId"], "Stops a voice tone analysis task."),
    "TagResource" => Requires(&["ResourceARN", "Tags"], "The ARN of the media pipeline that you want to tag. Consists of the pipeline's endpoint region, resource ID, and pipeline ID."),
    "UntagResource" => Requires(&["ResourceARN", "TagKeys"], "Removes any tags from a media pipeline."),
    "UpdateMediaInsightsPipelineConfiguration" => Requires(&["Identifier", "ResourceAccessRoleArn", "Elements"], "Updates the media insights pipeline's configuration settings."),
    "UpdateMediaInsightsPipelineStatus" => Requires(&["Identifier", "UpdateStatus"], "Updates the status of a media insights pipeline."),
}
