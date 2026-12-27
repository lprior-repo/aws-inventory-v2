service_policy! {
    "forecastquery", Vec::new();
    deny {
        QueryForecast => Paid,
        QueryWhatIfForecast => Paid,
    }
}
