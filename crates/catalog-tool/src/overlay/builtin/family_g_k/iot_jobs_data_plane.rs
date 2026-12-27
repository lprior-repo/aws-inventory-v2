reviewed_service! {
    "iot-jobs-data-plane", vec![];
    defer "Job execution can return jobDocument; start/update operations mutate devices/jobs. Pending-job discovery still requires thing identity and data-plane endpoint binding; none is approved." => [GetPendingJobExecutions];
    Mutating => [
        StartCommandExecution StartNextPendingJobExecution UpdateJobExecution
    ];
    Content => [DescribeJobExecution];
}
