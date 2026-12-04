use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[(
        "DescribeProjectVersions",
        "Required selectors ProjectArn are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members ProjectVersionDescriptions, NextToken. Pinned purpose: Lists and describes the versions of an Amazon Rekognition project. You can specify up to 10 model or adapter versions in ProjectVersionArns . If you don't specify a value, descriptions for all model/adapter versions in the project are returned. This ",
    )],
    denied: &[
        (
            DenyReason::Mutating,
            &[
                "AssociateFaces",
                "CopyProjectVersion",
                "CreateCollection",
                "CreateDataset",
                "CreateFaceLivenessSession",
                "CreateProject",
                "CreateProjectVersion",
                "CreateStreamProcessor",
                "CreateUser",
                "DeleteCollection",
                "DeleteDataset",
                "DeleteFaces",
                "DeleteProject",
                "DeleteProjectPolicy",
                "DeleteProjectVersion",
                "DeleteStreamProcessor",
                "DeleteUser",
                "DisassociateFaces",
                "PutProjectPolicy",
                "StartCelebrityRecognition",
            ],
        ),
        (
            DenyReason::Paid,
            &[
                "CompareFaces",
                "DetectCustomLabels",
                "DetectFaces",
                "DetectLabels",
                "DetectModerationLabels",
                "DetectProtectiveEquipment",
                "DetectText",
                "RecognizeCelebrities",
                "SearchFaces",
                "SearchFacesByImage",
            ],
        ),
        (
            DenyReason::Content,
            &[
                "GetContentModeration",
                "GetMediaAnalysisJob",
                "ListFaces",
                "ListProjectPolicies",
                "ListUsers",
            ],
        ),
    ],
};
