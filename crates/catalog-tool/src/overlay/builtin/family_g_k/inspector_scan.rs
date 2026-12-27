reviewed_service! {
    "inspector-scan", vec![];
    defer "ScanSbom performs billed vulnerability analysis on supplied software content; it does not enumerate inventory. No callable policy is approved." => [];
    Paid => [ScanSbom];
}
