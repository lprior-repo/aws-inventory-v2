use super::support::{arn_paged, queried, reviewed};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "forecast",
        vec![
            queried(
                arn_paged(
                    "ListDatasetGroups",
                    "DatasetGroups",
                    "DatasetGroupArn",
                    "NextToken",
                )?,
                &["DatasetGroupArn", "DatasetGroupName"],
            )?,
            queried(
                arn_paged(
                    "ListDatasetImportJobs",
                    "DatasetImportJobs",
                    "DatasetImportJobArn",
                    "NextToken",
                )?,
                &["DatasetImportJobArn", "DatasetImportJobName", "Status"],
            )?,
            queried(
                arn_paged("ListDatasets", "Datasets", "DatasetArn", "NextToken")?,
                &["DatasetArn", "DatasetName", "DatasetType"],
            )?,
            queried(
                arn_paged(
                    "ListExplainabilities",
                    "Explainabilities",
                    "ExplainabilityArn",
                    "NextToken",
                )?,
                &["ExplainabilityArn", "ExplainabilityName", "Status"],
            )?,
            queried(
                arn_paged(
                    "ListExplainabilityExports",
                    "ExplainabilityExports",
                    "ExplainabilityExportArn",
                    "NextToken",
                )?,
                &[
                    "ExplainabilityExportArn",
                    "ExplainabilityExportName",
                    "Status",
                ],
            )?,
            queried(
                arn_paged(
                    "ListForecastExportJobs",
                    "ForecastExportJobs",
                    "ForecastExportJobArn",
                    "NextToken",
                )?,
                &["ForecastExportJobArn", "ForecastExportJobName", "Status"],
            )?,
            queried(
                arn_paged("ListForecasts", "Forecasts", "ForecastArn", "NextToken")?,
                &[
                    "ForecastArn",
                    "PredictorArn",
                    "DatasetGroupArn",
                    "ForecastName",
                    "Status",
                ],
            )?,
            queried(
                arn_paged("ListMonitors", "Monitors", "MonitorArn", "NextToken")?,
                &["MonitorArn", "MonitorName", "Status"],
            )?,
            queried(
                arn_paged(
                    "ListPredictorBacktestExportJobs",
                    "PredictorBacktestExportJobs",
                    "PredictorBacktestExportJobArn",
                    "NextToken",
                )?,
                &[
                    "PredictorBacktestExportJobArn",
                    "PredictorBacktestExportJobName",
                    "Status",
                ],
            )?,
            queried(
                arn_paged("ListPredictors", "Predictors", "PredictorArn", "NextToken")?,
                &["PredictorArn", "DatasetGroupArn", "PredictorName", "Status"],
            )?,
            queried(
                arn_paged(
                    "ListWhatIfAnalyses",
                    "WhatIfAnalyses",
                    "WhatIfAnalysisArn",
                    "NextToken",
                )?,
                &[
                    "WhatIfAnalysisArn",
                    "ForecastArn",
                    "WhatIfAnalysisName",
                    "Status",
                ],
            )?,
            queried(
                arn_paged(
                    "ListWhatIfForecastExports",
                    "WhatIfForecastExports",
                    "WhatIfForecastExportArn",
                    "NextToken",
                )?,
                &[
                    "WhatIfForecastExportArn",
                    "WhatIfForecastExportName",
                    "Status",
                ],
            )?,
            queried(
                arn_paged(
                    "ListWhatIfForecasts",
                    "WhatIfForecasts",
                    "WhatIfForecastArn",
                    "NextToken",
                )?,
                &[
                    "WhatIfForecastArn",
                    "WhatIfAnalysisArn",
                    "WhatIfForecastName",
                    "Status",
                ],
            )?,
        ],
        &[
            super::s_forecast_decisions_0::ENTRIES,
            super::s_forecast_decisions_1::ENTRIES,
        ],
        &[],
    )
}
