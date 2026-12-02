use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "DescribeDatasetGroup" | "describe_dataset_group" | "DescribeForecast" | "describe_forecast" | "DescribeWhatIfForecastExport" | "describe_what_if_forecast_export" | "ListDatasetGroups" | "list_dataset_groups" | "ListDatasetImportJobs" | "list_dataset_import_jobs" | "ListDatasets" | "list_datasets" | "ListExplainabilities" | "list_explainabilities" | "ListExplainabilityExports" | "list_explainability_exports" | "ListForecastExportJobs" | "list_forecast_export_jobs" | "ListForecasts" | "list_forecasts" | "ListMonitors" | "list_monitors" | "ListPredictorBacktestExportJobs" | "list_predictor_backtest_export_jobs" | "ListPredictors" | "list_predictors" | "ListWhatIfAnalyses" | "list_what_if_analyses" | "ListWhatIfForecastExports" | "list_what_if_forecast_exports" | "ListWhatIfForecasts" | "list_what_if_forecasts")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeDatasetGroup" | "describe_dataset_group" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_dataset_group::invoke(context, input)); future.await }
        "DescribeForecast" | "describe_forecast" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_forecast::invoke(context, input)); future.await }
        "DescribeWhatIfForecastExport" | "describe_what_if_forecast_export" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_what_if_forecast_export::invoke(context, input)); future.await }
        "ListDatasetGroups" | "list_dataset_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_dataset_groups::invoke(context, input)); future.await }
        "ListDatasetImportJobs" | "list_dataset_import_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_dataset_import_jobs::invoke(context, input)); future.await }
        "ListDatasets" | "list_datasets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_datasets::invoke(context, input)); future.await }
        "ListExplainabilities" | "list_explainabilities" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_explainabilities::invoke(context, input)); future.await }
        "ListExplainabilityExports" | "list_explainability_exports" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_explainability_exports::invoke(context, input)); future.await }
        "ListForecastExportJobs" | "list_forecast_export_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_forecast_export_jobs::invoke(context, input)); future.await }
        "ListForecasts" | "list_forecasts" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_forecasts::invoke(context, input)); future.await }
        "ListMonitors" | "list_monitors" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_monitors::invoke(context, input)); future.await }
        "ListPredictorBacktestExportJobs" | "list_predictor_backtest_export_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_predictor_backtest_export_jobs::invoke(context, input)); future.await }
        "ListPredictors" | "list_predictors" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_predictors::invoke(context, input)); future.await }
        "ListWhatIfAnalyses" | "list_what_if_analyses" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_what_if_analyses::invoke(context, input)); future.await }
        "ListWhatIfForecastExports" | "list_what_if_forecast_exports" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_what_if_forecast_exports::invoke(context, input)); future.await }
        "ListWhatIfForecasts" | "list_what_if_forecasts" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_what_if_forecasts::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "forecast"))),
    }
}
