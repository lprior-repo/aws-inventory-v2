reviewed_service! {
    "uxc", &[];
    Custom("Account customization is a singleton with no returned account/resource identity; service lists are reference data.") => "GetAccountCustomizations";
    ReferenceData => "ListServices";
    Mutating => "UpdateAccountCustomizations";
}
