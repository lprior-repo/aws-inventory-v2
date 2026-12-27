service_policy! { "appconfigdata";
    review {
        "GetLatestConfiguration" => Requires(&["ConfigurationToken"], "Retrieves the latest deployed configuration. This API may return empty configuration data if the client already has the latest version. For more information about this API action and to view example CLI commands that show how to…"),
        "StartConfigurationSession" => Requires(&["ApplicationIdentifier", "EnvironmentIdentifier", "ConfigurationProfileIdentifier"], "Starts a configuration session used to retrieve a deployed configuration. For more information about this API action and to view example CLI commands that show how to use it with the GetLatestConfiguration API action, see…"),
    }
}
