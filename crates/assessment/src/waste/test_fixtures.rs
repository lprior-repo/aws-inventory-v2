use crate::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference,
    FactError, Finding, ReasonCode,
};
use crate::evidence::view::AssessmentView;
use crate::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

pub(crate) fn resource_key(
    kind: &str,
    id: &str,
) -> Result<ResourceKey, Box<dyn std::error::Error>> {
    let account = AccountId::parse("123456789012")?;
    let region = Region::parse("us-east-1")?;
    let parsed_kind = Kind::parse(kind)?;
    let parsed_id = ResourceId::parse(id)?;
    Ok(ResourceKey {
        account,
        region,
        kind: parsed_kind,
        id: parsed_id,
    })
}

pub(crate) fn finding_with_reference(
    rule_id: &[u8],
    rule_version: &[u8],
    subject: &str,
    source: &[u8],
    basis: AmountBasis,
    evidence_reference: EvidenceReference,
    period: u64,
) -> Result<Finding, FactError> {
    let scope = b"aws/123456789012";
    let envelope = Envelope::new(&crate::evidence::fact::EnvelopeInput {
        context: EvidenceContext::known(Eligibility::Eligible, scope)?,
        coverage_class: if basis == AmountBasis::Absent {
            CoverageClass::NoCoverage
        } else {
            CoverageClass::Fresh
        },
        reason_code: if basis == AmountBasis::Absent {
            ReasonCode::FieldAbsent
        } else {
            ReasonCode::None
        },
        observed_at_ms: 1_735_689_600_000,
        confidence_permille: 1000,
        amount_basis: basis,
    })?;
    Finding::new(&crate::evidence::fact::FindingInput {
        rule_id,
        rule_version,
        subject_key: subject.as_bytes(),
        evidence_source: source,
        evidence_reference,
        period,
        envelope,
    })
}

pub(crate) fn safe_report_with_consent<'view, 'data>(
    view: &'view AssessmentView<'data>,
    cost_consent: bool,
) -> Result<ShareSafeReport<'data>, Box<dyn std::error::Error>> {
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let mut policy = RedactionPolicy::new(&accounts, &resources, &contacts);
    if cost_consent {
        policy = policy.with_cost_consent();
    }
    Ok(share_view(view, &policy)?)
}

macro_rules! project_savings {
    (
        check: $check_ty:ty,
        source: $source:expr,
        finding: $finding_fn:ident,
        binding: $binding_fn:ident,
        assess: $assess_fn:ident,
        rates: $rates_ty:ident,
        input_arms: $( $pat:pat => $input_fn:ident ),* $(,)?
    ) => {
        fn project_savings(
            check: $check_ty,
            kind: &str,
            subject: &str,
            quantity: i128,
            rate: Option<i128>,
            cost_consent: bool,
        ) -> Result<String, String> {
            let resource_key = $crate::waste::test_fixtures::resource_key(kind, subject)
                .map_err(|error| error.to_string())?;
            let resource_finding = $finding_fn(
                check.as_str().as_bytes(),
                subject,
                $source.as_bytes(),
                AmountBasis::Gross {
                    usd_micros: 10_000_000,
                },
                23,
                17,
            )
            .map_err(|error| error.to_string())?;
            let keys = [resource_key];
            let findings = [&resource_finding];
            let view = view_for(&findings, &keys).map_err(|error| error.to_string())?;
            let mut input = match check {
                $( $pat => $input_fn(subject, quantity), )*
            };
            input.binding = $binding_fn(check, kind, subject, $source, 23, 17);
            let assessment = $assess_fn(
                &view,
                &request(
                    vec![input],
                    $rates_ty {
                        rate_per_unit: rate,
                    },
                ),
            );
            let mut recommendations = recommendations(&view, &assessment);
            let current = current_recommendations(&view, &assessment);
            assert_eq!(recommendations.len(), current.len());
            let Some(recommendation) = recommendations.pop() else {
                return Err("no recommendation produced".to_string());
            };
            let amount_text = priced_amount_text(&recommendation);
            let input = savings_input(
                &view,
                &assessment,
                &recommendation,
                amount_text.as_deref(),
                "USD",
                BillingPeriod::Monthly,
            )
            .map_err(|error| error.to_string())?
            .ok_or_else(|| "no priced savings row produced".to_string())?;
            let safe = $crate::waste::test_fixtures::safe_report_with_consent(&view, cost_consent)
                .map_err(|error| error.to_string())?;
            encode_savings_csv(&view, &safe, &[input]).map_err(|error| error.to_string())
        }
    };
}
pub(crate) use project_savings;
