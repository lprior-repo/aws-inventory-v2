use crate::classes::DenyReason;

define_overlay! { "marketplace-commerce-analytics";
    deny(DenyReason::Mutating) => [GenerateDataSet, StartSupportDataExport],
}
