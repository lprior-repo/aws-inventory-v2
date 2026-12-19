use super::redaction::{
    AppliedRedactions, RedactionCategory, RedactionError, RedactionPolicy, share_view,
};
use crate::evidence::view::AssessmentView;

mod decision;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShareReport {
    safe_view: serde_json::Value,
    manifest: ShareRedactionManifest,
}

pub fn share_report(
    view: &AssessmentView<'_>,
    policy: &RedactionPolicy<'_>,
) -> Result<ShareReport, RedactionError> {
    let outcome = share_view(view, policy)?;
    let (safe_view, applied) = outcome.into_safe_parts();
    Ok(ShareReport {
        safe_view,
        manifest: ShareRedactionManifest::from_applied(applied),
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShareRedactionManifest {
    account_identifier: bool,
    resource_identifier: bool,
    contact_information: bool,
}

impl ShareRedactionManifest {
    pub fn from_applied(applied: AppliedRedactions) -> Self {
        Self {
            account_identifier: applied.includes(RedactionCategory::AccountIdentifier),
            resource_identifier: applied.includes(RedactionCategory::ResourceIdentifier),
            contact_information: applied.includes(RedactionCategory::ContactInformation),
        }
    }

    pub fn includes(&self, category: RedactionCategory) -> bool {
        decision::category_present(
            self.account_identifier,
            self.resource_identifier,
            self.contact_information,
            category == RedactionCategory::AccountIdentifier,
            category == RedactionCategory::ResourceIdentifier,
            category == RedactionCategory::ContactInformation,
        )
    }

    pub fn categories(&self) -> impl Iterator<Item = RedactionCategory> + '_ {
        [
            RedactionCategory::AccountIdentifier,
            RedactionCategory::ResourceIdentifier,
            RedactionCategory::ContactInformation,
        ]
        .into_iter()
        .filter(|category| self.includes(*category))
    }

    pub fn is_empty(&self) -> bool {
        !self.account_identifier && !self.resource_identifier && !self.contact_information
    }

    pub fn category_mask(&self) -> u8 {
        decision::category_mask(
            self.account_identifier,
            self.resource_identifier,
            self.contact_information,
        )
    }

    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "redactions": self.categories().map(RedactionCategory::as_str).collect::<Vec<_>>(),
        })
    }
}

impl ShareReport {
    pub fn safe_view(&self) -> &serde_json::Value {
        &self.safe_view
    }

    pub fn manifest(&self) -> &ShareRedactionManifest {
        &self.manifest
    }

    pub fn into_parts(self) -> (serde_json::Value, ShareRedactionManifest) {
        (self.safe_view, self.manifest)
    }
}
