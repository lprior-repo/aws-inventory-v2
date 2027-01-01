use super::{Map, Value, json};
use crate::ops::o24::{ConditionalReason, ExtendedSupportAssessment, SupportCharge};
use crate::ops::rds_exposure::{RdsCostReport, RdsExposureStatus};
use crate::prices::p01::{Currency, Money, PriceDate};
use crate::prices::p02::PriceInstant;

pub(super) fn cost_json(report: &RdsCostReport<'_>) -> Result<Value, super::JsonError> {
    let mut item = Map::new();
    item.insert(
        "lifecycle_status".to_owned(),
        json!(match report.lifecycle().status {
            RdsExposureStatus::Complete => "complete",
            RdsExposureStatus::Incomplete => "incomplete",
            RdsExposureStatus::Unknown => "unknown",
        }),
    );
    item.insert(
        "coverage".to_owned(),
        json!(report.lifecycle().coverage.as_str()),
    );
    item.insert(
        "exposures".to_owned(),
        json_array(report.lifecycle().exposures.iter(), lifecycle_exposure_json)?,
    );
    item.insert(
        "milestones".to_owned(),
        json_array(report.lifecycle_milestones(), milestone_json)?,
    );
    item.insert(
        "unknown_lifecycles".to_owned(),
        json_array(report.lifecycle().unknowns.iter(), unknown_lifecycle_json)?,
    );
    item.insert(
        "issue".to_owned(),
        report.lifecycle().issue.map_or(Value::Null, |issue| {
            json!(match issue {
                crate::ops::rds_exposure::RdsExposureReportIssue::InputLimitExceeded => {
                    "input_limit_exceeded"
                }
                crate::ops::rds_exposure::RdsExposureReportIssue::Allocation => "allocation",
            })
        }),
    );
    match report.extended_support() {
        ExtendedSupportAssessment::Charged(cost) => {
            item.insert("status".to_owned(), json!("charged"));
            item.insert("total".to_owned(), money_json(&cost.total()));
            item.insert(
                "charges".to_owned(),
                json_array(cost.charges().iter(), support_charge_json)?,
            );
        }
        ExtendedSupportAssessment::NotEligible { source_id } => {
            item.insert("status".to_owned(), json!("not_eligible"));
            item.insert("enrollment_source".to_owned(), json!(source_id));
        }
        ExtendedSupportAssessment::Conditional { reason, source_id } => {
            item.insert("status".to_owned(), json!("conditional"));
            item.insert("reason".to_owned(), json!(conditional_reason_text(*reason)));
            item.insert("enrollment_source".to_owned(), json!(source_id));
        }
    }
    Ok(Value::Object(item))
}

fn json_array<T>(
    items: impl ExactSizeIterator<Item = T>,
    mut encode: impl FnMut(T) -> Value,
) -> Result<Value, super::JsonError> {
    if items.len() > crate::ops::maintenance_calendar::MAX_CALENDAR_ENTRIES {
        return Err(super::JsonError::InvalidField("rds_extended_support"));
    }
    let mut values = Vec::new();
    values
        .try_reserve_exact(items.len())
        .map_err(|_| super::JsonError::Allocation)?;
    values.extend(items.map(&mut encode));
    Ok(Value::Array(values))
}

fn lifecycle_exposure_json(exposure: &crate::ops::rds_exposure::RdsExposure<'_, '_>) -> Value {
    json!({
        "engine": exposure.engine.as_str(),
        "version": exposure.version.as_str(),
        "milestone": milestone_text(exposure.milestone_kind),
        "date": exposure.milestone_date.to_string(),
        "source": exposure.milestone_source_id,
    })
}

fn unknown_lifecycle_json(unknown: &crate::ops::rds_exposure::RdsUnknownLifecycle<'_>) -> Value {
    json!({
        "engine": unknown.engine.as_str(),
        "version": unknown.version.as_str(),
        "reason": match unknown.reason {
            crate::ops::rds_exposure::RdsExposureUnknownReason::NoMatchingLifecycle => "no_matching_lifecycle",
            crate::ops::rds_exposure::RdsExposureUnknownReason::AmbiguousMilestone => "ambiguous_milestone",
            crate::ops::rds_exposure::RdsExposureUnknownReason::InvalidSupportWindow => "invalid_support_window",
        },
    })
}

fn milestone_json(milestone: &crate::ops::rds_lifecycle::RdsMilestone) -> Value {
    json!({
        "engine": milestone.engine().as_str(),
        "version": milestone.version().as_str(),
        "kind": milestone_text(milestone.kind()),
        "date": milestone.date().to_string(),
        "source": milestone.source_id(),
    })
}
fn milestone_text(kind: crate::ops::calendar::MilestoneKind) -> &'static str {
    match kind {
        crate::ops::calendar::MilestoneKind::Deprecation => "deprecation",
        crate::ops::calendar::MilestoneKind::Block => "block",
        crate::ops::calendar::MilestoneKind::StandardSupportEnd => "standard_support_end",
        crate::ops::calendar::MilestoneKind::ExtendedSupportEnd => "extended_support_end",
    }
}

fn support_charge_json(charge: &SupportCharge<'_>) -> Value {
    let mut item = Map::new();
    item.insert("start".to_owned(), json!(instant_text(charge.start)));
    item.insert("end".to_owned(), json!(instant_text(charge.end)));
    item.insert("amount".to_owned(), money_json(&charge.total));
    item.insert(
        "usage".to_owned(),
        json!({
            "unit": "vCPU-hour",
            "quantity": decimal_json(charge.vcpu_hours.amount().scaled_units()),
            "type": charge.usage_type,
            "source": charge.usage_source_id,
        }),
    );
    item.insert("sku".to_owned(), json!(charge.sku));
    item.insert("rate_code".to_owned(), json!(charge.rate_code));
    item.insert(
        "rate_source_date".to_owned(),
        json!(date_text(charge.rate_source_date)),
    );
    item.insert(
        "rate_source_sha256".to_owned(),
        json!(hex_digest(&charge.rate_source_sha256)),
    );
    item.insert(
        "rate_effective_start".to_owned(),
        json!(instant_text(charge.rate_effective_start)),
    );
    item.insert(
        "rate_effective_end".to_owned(),
        charge
            .rate_effective_end
            .map_or(Value::Null, |end| json!(instant_text(end))),
    );
    item.insert(
        "enrollment_source".to_owned(),
        json!(charge.enrollment_source_id),
    );
    item.insert(
        "lifecycle_sources".to_owned(),
        json!(charge.lifecycle_source_ids),
    );
    item.insert("tier_source".to_owned(), json!(charge.tier_source_id));
    Value::Object(item)
}

fn money_json(money: &Money) -> Value {
    json!({
        "amount": decimal_json(money.scaled_units()),
        "currency": currency_text(money.currency()),
    })
}

fn decimal_json(scaled: i128) -> String {
    let negative = scaled < 0;
    let digits = scaled.unsigned_abs();
    let whole = digits / 10_000_000_000;
    let fraction = digits % 10_000_000_000;
    if negative {
        format!("-{whole}.{fraction:010}")
    } else {
        format!("{whole}.{fraction:010}")
    }
}

fn currency_text(currency: Currency) -> String {
    String::from_utf8_lossy(&currency.code()).into_owned()
}

fn date_text(date: PriceDate) -> String {
    format!("{:04}-{:02}-{:02}", date.year(), date.month(), date.day())
}

fn instant_text(instant: PriceInstant) -> String {
    let second = instant.second_of_day();
    format!(
        "{}T{:02}:{:02}:{:02}Z",
        date_text(instant.date()),
        second / 3600,
        second % 3600 / 60,
        second % 60
    )
}

fn hex_digest(digest: &[u8; 32]) -> String {
    fn digit(nibble: u8) -> char {
        if nibble < 10 {
            char::from(b'0'.saturating_add(nibble))
        } else {
            char::from(b'a'.saturating_add(nibble.saturating_sub(10)))
        }
    }
    let mut encoded = String::new();
    for byte in digest {
        encoded.push(digit(byte >> 4));
        encoded.push(digit(byte & 0x0f));
    }
    encoded
}

fn conditional_reason_text(reason: ConditionalReason) -> &'static str {
    match reason {
        ConditionalReason::EnrollmentUnknown => "enrollment_unknown",
        ConditionalReason::LifecycleUnavailable => "lifecycle_unavailable",
        ConditionalReason::TierUnproven => "tier_unproven",
        ConditionalReason::UsageUndercovered => "usage_undercovered",
    }
}

#[cfg(test)]
mod tests {
    use super::decimal_json;

    #[test]
    fn decimal_json_preserves_signed_fixed_scale_boundaries() {
        assert_eq!(
            decimal_json(i128::MIN),
            "-17014118346046923173168730371.5884105728"
        );
        assert_eq!(
            decimal_json(i128::MAX),
            "17014118346046923173168730371.5884105727"
        );
        assert_eq!(decimal_json(-1), "-0.0000000001");
        assert_eq!(decimal_json(0), "0.0000000000");
        assert_eq!(decimal_json(1), "0.0000000001");
        assert_eq!(decimal_json(-10_000_000_001), "-1.0000000001");
    }
}
