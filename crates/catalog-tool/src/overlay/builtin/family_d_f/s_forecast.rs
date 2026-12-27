use super::support::{entries, karn, op, reviewed, tok2};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "forecast",
        entries(&[
            op(
                "ListDatasetGroups",
                "DatasetGroups",
                karn("DatasetGroupArn"),
                tok2("NextToken", "NextToken"),
            )
            .query(&["DatasetGroupArn", "DatasetGroupName"]),
            op(
                "ListDatasetImportJobs",
                "DatasetImportJobs",
                karn("DatasetImportJobArn"),
                tok2("NextToken", "NextToken"),
            )
            .query(&["DatasetImportJobArn", "DatasetImportJobName", "Status"]),
            op(
                "ListDatasets",
                "Datasets",
                karn("DatasetArn"),
                tok2("NextToken", "NextToken"),
            )
            .query(&["DatasetArn", "DatasetName", "DatasetType"]),
            op(
                "ListExplainabilities",
                "Explainabilities",
                karn("ExplainabilityArn"),
                tok2("NextToken", "NextToken"),
            )
            .query(&["ExplainabilityArn", "ExplainabilityName", "Status"]),
            op(
                "ListExplainabilityExports",
                "ExplainabilityExports",
                karn("ExplainabilityExportArn"),
                tok2("NextToken", "NextToken"),
            )
            .query(&[
                "ExplainabilityExportArn",
                "ExplainabilityExportName",
                "Status",
            ]),
            op(
                "ListForecastExportJobs",
                "ForecastExportJobs",
                karn("ForecastExportJobArn"),
                tok2("NextToken", "NextToken"),
            )
            .query(&["ForecastExportJobArn", "ForecastExportJobName", "Status"]),
            op(
                "ListForecasts",
                "Forecasts",
                karn("ForecastArn"),
                tok2("NextToken", "NextToken"),
            )
            .query(&[
                "ForecastArn",
                "PredictorArn",
                "DatasetGroupArn",
                "ForecastName",
                "Status",
            ]),
            op(
                "ListMonitors",
                "Monitors",
                karn("MonitorArn"),
                tok2("NextToken", "NextToken"),
            )
            .query(&["MonitorArn", "MonitorName", "Status"]),
            op(
                "ListPredictorBacktestExportJobs",
                "PredictorBacktestExportJobs",
                karn("PredictorBacktestExportJobArn"),
                tok2("NextToken", "NextToken"),
            )
            .query(&[
                "PredictorBacktestExportJobArn",
                "PredictorBacktestExportJobName",
                "Status",
            ]),
            op(
                "ListPredictors",
                "Predictors",
                karn("PredictorArn"),
                tok2("NextToken", "NextToken"),
            )
            .query(&["PredictorArn", "DatasetGroupArn", "PredictorName", "Status"]),
            op(
                "ListWhatIfAnalyses",
                "WhatIfAnalyses",
                karn("WhatIfAnalysisArn"),
                tok2("NextToken", "NextToken"),
            )
            .query(&[
                "WhatIfAnalysisArn",
                "ForecastArn",
                "WhatIfAnalysisName",
                "Status",
            ]),
            op(
                "ListWhatIfForecastExports",
                "WhatIfForecastExports",
                karn("WhatIfForecastExportArn"),
                tok2("NextToken", "NextToken"),
            )
            .query(&[
                "WhatIfForecastExportArn",
                "WhatIfForecastExportName",
                "Status",
            ]),
            op(
                "ListWhatIfForecasts",
                "WhatIfForecasts",
                karn("WhatIfForecastArn"),
                tok2("NextToken", "NextToken"),
            )
            .query(&[
                "WhatIfForecastArn",
                "WhatIfAnalysisArn",
                "WhatIfForecastName",
                "Status",
            ]),
        ])?,
        &[
            super::s_forecast_decisions_0::ENTRIES,
            super::s_forecast_decisions_1::ENTRIES,
        ],
        &[],
    )
}
