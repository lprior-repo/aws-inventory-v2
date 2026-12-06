use super::{NameError, ServiceOverlay, construction};
use crate::overlay::{ContextSource, MemberPath, RowOperand, RowPredicate, RowValueType};
mod calls_0;
mod calls_1;
mod decisions_0;
mod decisions_1;

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    let mut overlay = construction::reviewed(
        "route53resolver",
        &[calls_0::CALLS, calls_1::CALLS],
        &[decisions_0::DECISIONS, decisions_1::DECISIONS],
    )?;
    // Provider-managed domain lists carry ManagedOwnerName and ARNs outside the
    // account trust scope; exclude them before identity validation.
    let operation = overlay
        .operations
        .get_mut("ListFirewallDomainLists")
        .ok_or_else(|| NameError {
            value: "route53resolver/ListFirewallDomainLists: operation absent".to_owned(),
        })?;
    operation.row_policy.owned = Some(RowPredicate::Absent(RowOperand {
        source: ContextSource::SelectedItem,
        path: MemberPath::selected("ManagedOwnerName")?,
        value_type: RowValueType::String,
    }));
    Ok(overlay)
}
