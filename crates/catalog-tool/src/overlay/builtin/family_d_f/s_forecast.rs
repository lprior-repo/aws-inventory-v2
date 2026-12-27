use super::support::{inventory_rows, karn, next_token, reviewed};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "forecast",
        inventory_rows! {
            "ListDatasetGroups" => listed("DatasetGroups", karn("DatasetGroupArn"),
                next_token(), &["DatasetGroupArn", "DatasetGroupName"]),
            "ListDatasetImportJobs" => listed("DatasetImportJobs", karn("DatasetImportJobArn"),
                next_token(), &["DatasetImportJobArn", "DatasetImportJobName", "Status"]),
            "ListDatasets" => listed("Datasets", karn("DatasetArn"), next_token(),
                &["DatasetArn", "DatasetName", "DatasetType"]),
            "ListExplainabilities" => listed("Explainabilities", karn("ExplainabilityArn"),
                next_token(), &["ExplainabilityArn", "ExplainabilityName", "Status"]),
            "ListExplainabilityExports" => listed("ExplainabilityExports", karn("ExplainabilityExportArn"),
                next_token(),
                &["ExplainabilityExportArn", "ExplainabilityExportName", "Status"]),
            "ListForecastExportJobs" => listed("ForecastExportJobs", karn("ForecastExportJobArn"),
                next_token(), &["ForecastExportJobArn", "ForecastExportJobName", "Status"]),
            "ListForecasts" => listed("Forecasts", karn("ForecastArn"), next_token(),
                &["ForecastArn", "PredictorArn", "DatasetGroupArn", "ForecastName", "Status"]),
            "ListMonitors" => listed("Monitors", karn("MonitorArn"), next_token(),
                &["MonitorArn", "MonitorName", "Status"]),
            "ListPredictorBacktestExportJobs" => listed("PredictorBacktestExportJobs",
                karn("PredictorBacktestExportJobArn"), next_token(),
                &["PredictorBacktestExportJobArn", "PredictorBacktestExportJobName", "Status"]),
            "ListPredictors" => listed("Predictors", karn("PredictorArn"), next_token(),
                &["PredictorArn", "DatasetGroupArn", "PredictorName", "Status"]),
            "ListWhatIfAnalyses" => listed("WhatIfAnalyses", karn("WhatIfAnalysisArn"),
                next_token(),
                &["WhatIfAnalysisArn", "ForecastArn", "WhatIfAnalysisName", "Status"]),
            "ListWhatIfForecastExports" => listed("WhatIfForecastExports", karn("WhatIfForecastExportArn"),
                next_token(),
                &["WhatIfForecastExportArn", "WhatIfForecastExportName", "Status"]),
            "ListWhatIfForecasts" => listed("WhatIfForecasts", karn("WhatIfForecastArn"),
                next_token(),
                &["WhatIfForecastArn", "WhatIfAnalysisArn", "WhatIfForecastName", "Status"]),
        }?,
        &[
            super::s_forecast_decisions_0::ENTRIES,
            super::s_forecast_decisions_1::ENTRIES,
        ],
        &[],
    )
}
