use super::support::*;

plans! { part_0 {
    ("ListEntitiesDetectionV2Jobs", list_async_jobs()?),
    ("ListICD10CMInferenceJobs", list_async_jobs()?),
    ("ListPHIDetectionJobs", list_async_jobs()?),
    ("ListRxNormInferenceJobs", list_async_jobs()?),
    ("ListSNOMEDCTInferenceJobs", list_async_jobs()?),
}}

fn list_async_jobs() -> Result<OperationOverlay, NameError> {
    Ok(OperationOverlay {
        queryable: vec![path("JobId")?],
        ..read(
            "ComprehendMedicalAsyncJobPropertiesList",
            Identity::Key(vec![path("JobId")?]),
            Scope::Region,
            token("NextToken", "NextToken")?,
        )?
    })
}

// Explicit review decisions; Smithy supplies diagnostic text only.
model_deferrals! { pub(super),
    DescribeEntitiesDetectionV2Job, DescribeICD10CMInferenceJob, DescribePHIDetectionJob,
    DescribeRxNormInferenceJob, DescribeSNOMEDCTInferenceJob, DetectEntities, DetectEntitiesV2,
    DetectPHI, InferICD10CM, InferRxNorm, InferSNOMEDCT, StartEntitiesDetectionV2Job,
    StartICD10CMInferenceJob, StartPHIDetectionJob, StartRxNormInferenceJob,
    StartSNOMEDCTInferenceJob, StopEntitiesDetectionV2Job, StopICD10CMInferenceJob,
    StopPHIDetectionJob, StopRxNormInferenceJob, StopSNOMEDCTInferenceJob,
}
