use super::super::service;
use super::{defer, deny, textract_plans_1};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    service(
        "textract",
        vec![
            ("AnalyzeDocument", deny(DenyReason::Content)),
            ("AnalyzeExpense", deny(DenyReason::Content)),
            ("AnalyzeID", deny(DenyReason::Content)),
            ("CreateAdapter", deny(DenyReason::Mutating)),
            ("CreateAdapterVersion", deny(DenyReason::Mutating)),
            ("CreateBlueprint", deny(DenyReason::Mutating)),
            ("CreateBlueprintVersion", deny(DenyReason::Mutating)),
            ("CreateProject", deny(DenyReason::Mutating)),
            ("DeleteAdapter", deny(DenyReason::Mutating)),
            ("DeleteAdapterVersion", deny(DenyReason::Mutating)),
            ("DeleteBlueprint", deny(DenyReason::Mutating)),
            ("DeleteProject", deny(DenyReason::Mutating)),
            ("DetectDocumentText", deny(DenyReason::Content)),
            ("GetAdapter", textract_plans_1::get_adapter()?),
            (
                "GetAdapterVersion",
                textract_plans_1::get_adapter_version()?,
            ),
            ("GetDocumentAnalysis", deny(DenyReason::Content)),
            ("GetDocumentTextDetection", deny(DenyReason::Content)),
            (
                "GetBlueprint",
                defer(
                    "Requires a caller-supplied blueprint identifier; no reviewed list binding provides complete project/blueprint identity yet.",
                ),
            ),
            ("GetExpenseAnalysis", deny(DenyReason::Content)),
            ("GetLendingAnalysis", deny(DenyReason::Content)),
            ("GetDocumentInsights", deny(DenyReason::Content)),
            ("GetLendingAnalysisSummary", deny(DenyReason::Content)),
            ("ListAdapters", textract_plans_1::list_adapters()?),
            (
                "GetProject",
                defer(
                    "Requires a caller-supplied project identifier; no reviewed list binding provides complete project identity yet.",
                ),
            ),
            (
                "ListAdapterVersions",
                textract_plans_1::list_adapter_versions()?,
            ),
            (
                "ListBlueprints",
                defer(
                    "Requires a caller-supplied project identifier; project discovery and complete blueprint identity are not reviewed.",
                ),
            ),
            (
                "ListProjects",
                defer(
                    "Project inventory identity and account-wide discovery are not reviewed; no safe root binding is available.",
                ),
            ),
            (
                "ListTagsForResource",
                defer(
                    "Tag-only response omits the resource identity; the runtime does not yet merge bound-parent identity into complete tag-only observations.",
                ),
            ),
            ("StartDocumentAnalysis", deny(DenyReason::Mutating)),
            ("StartDocumentInsights", deny(DenyReason::Mutating)),
            ("StartDocumentTextDetection", deny(DenyReason::Mutating)),
            ("StartExpenseAnalysis", deny(DenyReason::Mutating)),
            ("StartLendingAnalysis", deny(DenyReason::Mutating)),
            ("TagResource", deny(DenyReason::Mutating)),
            ("UntagResource", deny(DenyReason::Mutating)),
            ("UpdateAdapter", deny(DenyReason::Mutating)),
            ("UpdateBlueprint", deny(DenyReason::Mutating)),
            ("UpdateProject", deny(DenyReason::Mutating)),
        ],
    )
}
