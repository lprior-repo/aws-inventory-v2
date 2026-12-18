use super::{q03, PreviewError};
use q03::Scalar;
use super::super::q10::{BillingConstraint, BillingPeriod, FieldRef, VisiblePlan};

pub(super) struct ReadRequest {
    pub sql: String,
    pub parameters: Vec<Scalar>,
}

pub(super) fn for_visible_plan(plan: &VisiblePlan) -> Result<ReadRequest, PreviewError> {
    let BillingConstraint::Filter(billing) = plan.billing() else {
        return Err(PreviewError::QueryRejected);
    };
    let ownership = plan.ownership();
    let mut sql = String::new();
    let mut parameters = Vec::new();
    sql.try_reserve_exact(1_024).map_err(|_| PreviewError::Allocation)?;
    parameters.try_reserve_exact(4).map_err(|_| PreviewError::Allocation)?;
    sql.push_str("SELECT ");
    push_relation_and_field(&mut sql, "r", plan.rds_resource_key());
    sql.push_str(" FROM ");
    sql.push_str(plan.rds_kind().relation());
    sql.push_str(" AS r JOIN ");
    sql.push_str(ownership.resource_key().relation());
    sql.push_str(" AS o ON o.");
    push_column(&mut sql, ownership.resource_key());
    sql.push_str(" = r.");
    push_column(&mut sql, plan.rds_resource_key());
    sql.push_str(" JOIN ");
    sql.push_str(billing.resource_key().relation());
    sql.push_str(" AS b ON b.");
    push_column(&mut sql, billing.resource_key());
    sql.push_str(" = r.");
    push_column(&mut sql, plan.rds_resource_key());
    sql.push_str(" WHERE r.");
    push_column(&mut sql, plan.rds_kind());
    sql.push_str(" = $1 AND o.");
    push_column(&mut sql, ownership.owner_absent());
    sql.push_str(" = TRUE AND o.");
    push_column(&mut sql, ownership.evidence_complete());
    sql.push_str(" = TRUE AND b.");
    push_column(&mut sql, billing.amount().field());
    sql.push_str(" > $2 AND b.");
    push_column(&mut sql, billing.currency());
    sql.push_str(" = $3 AND b.");
    push_column(&mut sql, billing.period());
    sql.push_str(" = $4 ORDER BY r.");
    push_column(&mut sql, plan.rds_resource_key());
    sql.push_str(" LIMIT 10000");
    parameters.push(Scalar::Text(std::sync::Arc::<str>::from(plan.rds_kind_value())));
    parameters.push(Scalar::Integer(plan.threshold().amount_minor()));
    parameters.push(Scalar::Text(std::sync::Arc::<str>::from("USD")));
    parameters.push(Scalar::Text(std::sync::Arc::<str>::from(format_period(plan.period()))));
    if parameters.len() > q03::MAX_BIND_VALUES { return Err(PreviewError::BindRejected); }
    Ok(ReadRequest { sql, parameters })
}

fn push_relation_and_field(sql: &mut String, alias: &str, field: &FieldRef) {
    sql.push_str(alias);
    sql.push('.');
    push_column(sql, field);
}

fn push_column(sql: &mut String, field: &FieldRef) {
    sql.push_str(field.column());
}

fn format_period(period: BillingPeriod) -> String {
    format!("{:04}-{:02}", period.year(), period.month())
}
