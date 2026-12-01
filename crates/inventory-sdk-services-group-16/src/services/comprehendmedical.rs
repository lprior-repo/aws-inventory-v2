use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "comprehendmedical/op_list_entities_detection_v2_jobs.rs"]
mod op_list_entities_detection_v2_jobs;
#[path = "comprehendmedical/op_list_icd10_cm_inference_jobs.rs"]
mod op_list_icd10_cm_inference_jobs;
#[path = "comprehendmedical/op_list_phi_detection_jobs.rs"]
mod op_list_phi_detection_jobs;
#[path = "comprehendmedical/op_list_rx_norm_inference_jobs.rs"]
mod op_list_rx_norm_inference_jobs;
#[path = "comprehendmedical/op_list_snomedct_inference_jobs.rs"]
mod op_list_snomedct_inference_jobs;

fn client(context: &Context) -> Result<aws_sdk_comprehendmedical::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_comprehendmedical::Client>("aws_sdk_comprehendmedical", context.max_body_bytes(), || {
        let config = aws_sdk_comprehendmedical::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_comprehendmedical::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "ListEntitiesDetectionV2Jobs" | "list_entities_detection_v2_jobs" => true,
        "ListICD10CMInferenceJobs" | "list_icd10_cm_inference_jobs" => true,
        "ListPHIDetectionJobs" | "list_phi_detection_jobs" => true,
        "ListRxNormInferenceJobs" | "list_rx_norm_inference_jobs" => true,
        "ListSNOMEDCTInferenceJobs" | "list_snomedct_inference_jobs" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListEntitiesDetectionV2Jobs" | "list_entities_detection_v2_jobs" => op_list_entities_detection_v2_jobs::invoke(context, input).await,
        "ListICD10CMInferenceJobs" | "list_icd10_cm_inference_jobs" => op_list_icd10_cm_inference_jobs::invoke(context, input).await,
        "ListPHIDetectionJobs" | "list_phi_detection_jobs" => op_list_phi_detection_jobs::invoke(context, input).await,
        "ListRxNormInferenceJobs" | "list_rx_norm_inference_jobs" => op_list_rx_norm_inference_jobs::invoke(context, input).await,
        "ListSNOMEDCTInferenceJobs" | "list_snomedct_inference_jobs" => op_list_snomedct_inference_jobs::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "comprehendmedical"))),
    }
}
