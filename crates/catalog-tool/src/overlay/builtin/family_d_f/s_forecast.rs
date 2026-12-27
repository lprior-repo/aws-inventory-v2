use super::support::{inventory_rows, karn, reviewed, tok2};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "forecast",
        inventory_rows! {
            "ListDatasetGroups" => listed("DatasetGroups", karn("DatasetGroupArn"),
                tok2("NextToken", "NextToken"), &["DatasetGroupArn", "DatasetGroupName"]),
            "ListDatasetImportJobs" => listed("DatasetImportJobs", karn("DatasetImportJobArn"),
                tok2("NextToken", "NextToken"), &["DatasetImportJobArn", "DatasetImportJobName", "Status"]),
            "ListDatasets" => listed("Datasets", karn("DatasetArn"), tok2("NextToken", "NextToken"),
                &["DatasetArn", "DatasetName", "DatasetType"]),
            "ListExplainabilities" => listed("Explainabilities", karn("ExplainabilityArn"),
                tok2("NextToken", "NextToken"), &["ExplainabilityArn", "ExplainabilityName", "Status"]),
            "ListExplainabilityExports" => listed("ExplainabilityExports", karn("ExplainabilityExportArn"),
                tok2("NextToken", "NextToken"),
                &["ExplainabilityExportArn", "ExplainabilityExportName", "Status"]),
            "ListForecastExportJobs" => listed("ForecastExportJobs", karn("ForecastExportJobArn"),
                tok2("NextToken", "NextToken"), &["ForecastExportJobArn", "ForecastExportJobName", "Status"]),
            "ListForecasts" => listed("Forecasts", karn("ForecastArn"), tok2("NextToken", "NextToken"),
                &["ForecastArn", "PredictorArn", "DatasetGroupArn", "ForecastName", "Status"]),
            "ListMonitors" => listed("Monitors", karn("MonitorArn"), tok2("NextToken", "NextToken"),
                &["MonitorArn", "MonitorName", "Status"]),
            "ListPredictorBacktestExportJobs" => listed("PredictorBacktestExportJobs",
                karn("PredictorBacktestExportJobArn"), tok2("NextToken", "NextToken"),
                &["PredictorBacktestExportJobArn", "PredictorBacktestExportJobName", "Status"]),
            "ListPredictors" => listed("Predictors", karn("PredictorArn"), tok2("NextToken", "NextToken"),
                &["PredictorArn", "DatasetGroupArn", "PredictorName", "Status"]),
            "ListWhatIfAnalyses" => listed("WhatIfAnalyses", karn("WhatIfAnalysisArn"),
                tok2("NextToken", "NextToken"),
                &["WhatIfAnalysisArn", "ForecastArn", "WhatIfAnalysisName", "Status"]),
            "ListWhatIfForecastExports" => listed("WhatIfForecastExports", karn("WhatIfForecastExportArn"),
                tok2("NextToken", "NextToken"),
                &["WhatIfForecastExportArn", "WhatIfForecastExportName", "Status"]),
            "ListWhatIfForecasts" => listed("WhatIfForecasts", karn("WhatIfForecastArn"),
                tok2("NextToken", "NextToken"),
                &["WhatIfForecastArn", "WhatIfAnalysisArn", "WhatIfForecastName", "Status"]),
        }?,
        &[
            super::s_forecast_decisions_0::ENTRIES,
            super::s_forecast_decisions_1::ENTRIES,
        ],
        &[],
    )
}
