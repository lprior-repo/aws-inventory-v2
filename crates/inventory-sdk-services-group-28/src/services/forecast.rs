use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "forecast/op_describe_dataset_group.rs"]
mod op_describe_dataset_group;
#[path = "forecast/op_describe_forecast.rs"]
mod op_describe_forecast;
#[path = "forecast/op_describe_what_if_forecast_export.rs"]
mod op_describe_what_if_forecast_export;
#[path = "forecast/op_list_dataset_groups.rs"]
mod op_list_dataset_groups;
#[path = "forecast/op_list_dataset_import_jobs.rs"]
mod op_list_dataset_import_jobs;
#[path = "forecast/op_list_datasets.rs"]
mod op_list_datasets;
#[path = "forecast/op_list_explainabilities.rs"]
mod op_list_explainabilities;
#[path = "forecast/op_list_explainability_exports.rs"]
mod op_list_explainability_exports;
#[path = "forecast/op_list_forecast_export_jobs.rs"]
mod op_list_forecast_export_jobs;
#[path = "forecast/op_list_forecasts.rs"]
mod op_list_forecasts;
#[path = "forecast/op_list_monitors.rs"]
mod op_list_monitors;
#[path = "forecast/op_list_predictor_backtest_export_jobs.rs"]
mod op_list_predictor_backtest_export_jobs;
#[path = "forecast/op_list_predictors.rs"]
mod op_list_predictors;
#[path = "forecast/op_list_what_if_analyses.rs"]
mod op_list_what_if_analyses;
#[path = "forecast/op_list_what_if_forecast_exports.rs"]
mod op_list_what_if_forecast_exports;
#[path = "forecast/op_list_what_if_forecasts.rs"]
mod op_list_what_if_forecasts;

fn client(context: &Context) -> Result<aws_sdk_forecast::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_forecast::Client>("aws_sdk_forecast", context.max_body_bytes(), || {
        let config = aws_sdk_forecast::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_forecast::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "DescribeDatasetGroup" | "describe_dataset_group" => true,
        "DescribeForecast" | "describe_forecast" => true,
        "DescribeWhatIfForecastExport" | "describe_what_if_forecast_export" => true,
        "ListDatasetGroups" | "list_dataset_groups" => true,
        "ListDatasetImportJobs" | "list_dataset_import_jobs" => true,
        "ListDatasets" | "list_datasets" => true,
        "ListExplainabilities" | "list_explainabilities" => true,
        "ListExplainabilityExports" | "list_explainability_exports" => true,
        "ListForecastExportJobs" | "list_forecast_export_jobs" => true,
        "ListForecasts" | "list_forecasts" => true,
        "ListMonitors" | "list_monitors" => true,
        "ListPredictorBacktestExportJobs" | "list_predictor_backtest_export_jobs" => true,
        "ListPredictors" | "list_predictors" => true,
        "ListWhatIfAnalyses" | "list_what_if_analyses" => true,
        "ListWhatIfForecastExports" | "list_what_if_forecast_exports" => true,
        "ListWhatIfForecasts" | "list_what_if_forecasts" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeDatasetGroup" | "describe_dataset_group" => op_describe_dataset_group::invoke(context, input).await,
        "DescribeForecast" | "describe_forecast" => op_describe_forecast::invoke(context, input).await,
        "DescribeWhatIfForecastExport" | "describe_what_if_forecast_export" => op_describe_what_if_forecast_export::invoke(context, input).await,
        "ListDatasetGroups" | "list_dataset_groups" => op_list_dataset_groups::invoke(context, input).await,
        "ListDatasetImportJobs" | "list_dataset_import_jobs" => op_list_dataset_import_jobs::invoke(context, input).await,
        "ListDatasets" | "list_datasets" => op_list_datasets::invoke(context, input).await,
        "ListExplainabilities" | "list_explainabilities" => op_list_explainabilities::invoke(context, input).await,
        "ListExplainabilityExports" | "list_explainability_exports" => op_list_explainability_exports::invoke(context, input).await,
        "ListForecastExportJobs" | "list_forecast_export_jobs" => op_list_forecast_export_jobs::invoke(context, input).await,
        "ListForecasts" | "list_forecasts" => op_list_forecasts::invoke(context, input).await,
        "ListMonitors" | "list_monitors" => op_list_monitors::invoke(context, input).await,
        "ListPredictorBacktestExportJobs" | "list_predictor_backtest_export_jobs" => op_list_predictor_backtest_export_jobs::invoke(context, input).await,
        "ListPredictors" | "list_predictors" => op_list_predictors::invoke(context, input).await,
        "ListWhatIfAnalyses" | "list_what_if_analyses" => op_list_what_if_analyses::invoke(context, input).await,
        "ListWhatIfForecastExports" | "list_what_if_forecast_exports" => op_list_what_if_forecast_exports::invoke(context, input).await,
        "ListWhatIfForecasts" | "list_what_if_forecasts" => op_list_what_if_forecasts::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "forecast"))),
    }
}
