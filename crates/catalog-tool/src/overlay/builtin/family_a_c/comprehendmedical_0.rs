use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListEntitiesDetectionV2Jobs",
            OperationOverlay {
                queryable: vec![path("JobId")?],
                ..read(
                    "ComprehendMedicalAsyncJobPropertiesList",
                    Identity::Key(vec![path("JobId")?]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListICD10CMInferenceJobs",
            OperationOverlay {
                queryable: vec![path("JobId")?],
                ..read(
                    "ComprehendMedicalAsyncJobPropertiesList",
                    Identity::Key(vec![path("JobId")?]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListPHIDetectionJobs",
            OperationOverlay {
                queryable: vec![path("JobId")?],
                ..read(
                    "ComprehendMedicalAsyncJobPropertiesList",
                    Identity::Key(vec![path("JobId")?]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListRxNormInferenceJobs",
            OperationOverlay {
                queryable: vec![path("JobId")?],
                ..read(
                    "ComprehendMedicalAsyncJobPropertiesList",
                    Identity::Key(vec![path("JobId")?]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListSNOMEDCTInferenceJobs",
            OperationOverlay {
                queryable: vec![path("JobId")?],
                ..read(
                    "ComprehendMedicalAsyncJobPropertiesList",
                    Identity::Key(vec![path("JobId")?]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![])
}

// Explicit review decisions; Smithy supplies diagnostic text only.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "DescribeEntitiesDetectionV2Job",
    "DescribeICD10CMInferenceJob",
    "DescribePHIDetectionJob",
    "DescribeRxNormInferenceJob",
    "DescribeSNOMEDCTInferenceJob",
    "DetectEntities",
    "DetectEntitiesV2",
    "DetectPHI",
    "InferICD10CM",
    "InferRxNorm",
    "InferSNOMEDCT",
    "StartEntitiesDetectionV2Job",
    "StartICD10CMInferenceJob",
    "StartPHIDetectionJob",
    "StartRxNormInferenceJob",
    "StartSNOMEDCTInferenceJob",
    "StopEntitiesDetectionV2Job",
    "StopICD10CMInferenceJob",
    "StopPHIDetectionJob",
    "StopRxNormInferenceJob",
    "StopSNOMEDCTInferenceJob",
];
