service_policy! { "account-access-runtime";
    review {
        "GetRoleCredentials" => Requires(&["tenantId", "roleArn", "accessType"], "Returns temporary Amazon Web Services credentials for a role that you are entitled to assume within a tenant. You can use these credentials for programmatic access with the CLI or an Amazon Web Services SDK. If you aren't…"),
        "ListRoles" => Requires(&["tenantId"], "Returns the roles that you are entitled to access within a tenant. The results are paginated. Use a returned role with GetRoleCredentials to obtain temporary credentials."),
    }
}
