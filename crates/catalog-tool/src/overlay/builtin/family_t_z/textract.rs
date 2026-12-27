use super::{Policy, reviewed};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "textract",
        super::rows::compiled(super::textract_plans_1::ROWS)?,
        &[
            (
                "AnalyzeDocument AnalyzeExpense AnalyzeID DetectDocumentText GetDocumentAnalysis GetDocumentTextDetection GetExpenseAnalysis GetLendingAnalysis GetDocumentInsights GetLendingAnalysisSummary",
                Policy::Content,
            ),
            (
                "CreateAdapter CreateAdapterVersion CreateBlueprint CreateBlueprintVersion CreateProject DeleteAdapter DeleteAdapterVersion DeleteBlueprint DeleteProject StartDocumentAnalysis StartDocumentInsights StartDocumentTextDetection StartExpenseAnalysis StartLendingAnalysis TagResource UntagResource UpdateAdapter UpdateBlueprint UpdateProject",
                Policy::Mutating,
            ),
            (
                "GetBlueprint",
                Policy::Custom(
                    "Requires a caller-supplied blueprint identifier; no reviewed list binding provides complete project/blueprint identity yet.",
                ),
            ),
            (
                "GetProject",
                Policy::Custom(
                    "Requires a caller-supplied project identifier; no reviewed list binding provides complete project identity yet.",
                ),
            ),
            (
                "ListBlueprints",
                Policy::Custom(
                    "Returns AWS-managed and account blueprints with no reviewed ResourceOwner=SELF scope; AWS-managed blueprints are not owned inventory.",
                ),
            ),
            ("ListTagsForResource", Policy::TagOnly),
        ],
    )
}
