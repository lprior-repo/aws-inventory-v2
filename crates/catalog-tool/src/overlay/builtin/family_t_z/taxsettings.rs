reviewed_service! {
    "taxsettings", &[];
    Mutating => "BatchDeleteTaxRegistration BatchPutTaxRegistration DeleteSupplementalTaxRegistration DeleteTaxRegistration PutSupplementalTaxRegistration PutTaxExemption PutTaxInheritance PutTaxRegistration";
    Content => "BatchGetTaxExemptions GetTaxRegistration GetTaxRegistrationDocument ListSupplementalTaxRegistrations ListTaxExemptions ListTaxRegistrations";
    ReferenceData => "GetTaxExemptionTypes";
    Custom("Tax account configuration has no independently identifiable inventory resource; tax registration documents and financial records are excluded.") => "GetTaxInheritance";
}
