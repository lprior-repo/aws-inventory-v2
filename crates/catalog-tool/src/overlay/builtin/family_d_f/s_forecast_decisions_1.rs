use super::support::{Review, decisions};
decisions! {
    "DescribeForecastExportJob" => Review::requires("ForecastExportJobArn", "Describes a forecast export job created using the CreateForecastExportJob operation."),
    "DescribeMonitor" => Review::requires("MonitorArn", "Describes a monitor resource."),
    "DescribePredictor" => Review::requires("PredictorArn", "This operation is only valid for legacy predictors created with CreatePredictor."),
    "DescribePredictorBacktestExportJob" => Review::requires("PredictorBacktestExportJobArn", "Describes a predictor backtest export job created using the CreatePredictorBacktestExportJob operation."),
    "DescribeWhatIfAnalysis" => Review::requires("WhatIfAnalysisArn", "Describes the what-if analysis created using the CreateWhatIfAnalysis operation."),
    "DescribeWhatIfForecast" => Review::requires("WhatIfForecastArn", "Describes the what-if forecast created using the CreateWhatIfForecast operation."),
    "DescribeWhatIfForecastExport" => Review::requires("WhatIfForecastExportArn", "Describes the what-if forecast export created using the CreateWhatIfForecastExport operation."),
    "GetAccuracyMetrics" => Review::requires("PredictorArn", "Provides metrics on the accuracy of the models that were trained by the CreatePredictor operation."),
    "ListMonitorEvaluations" => Review::custom("Requires MonitorArn available from ListMonitors.MonitorArn, but evaluation records are monitoring results/events, not independently owned Forecast inventory resources.", "Returns a list of the monitoring evaluation results and predictor events collected by the monitor resource during different windows of time."),
    "ListTagsForResource" => Review::requires("ResourceArn", "Lists the tags for an Amazon Forecast resource."),
    "ResumeResource" => Review::requires("ResourceArn", "Resumes a stopped monitor resource."),
    "StopResource" => Review::requires("ResourceArn", "Stops a resource."),
    "TagResource" => Review::requires("ResourceArn, Tags", "Associates the specified tags to a resource with the specified resourceArn ."),
    "UntagResource" => Review::requires("ResourceArn, TagKeys", "Deletes the specified tags from a resource."),
    "UpdateDatasetGroup" => Review::requires("DatasetGroupArn, DatasetArns", "Replaces the datasets in a dataset group with the specified datasets."),
}
