use super::{HealthEvidenceError, MAX_EVENT_ARN_BYTES};
use inventory_core::inventory::{AccountId, Region};
pub(super) fn validate_source(value: &str) -> Result<(), HealthEvidenceError> {
    if value.is_empty() || value.len() > super::super::calendar::MAX_SOURCE_ID_BYTES {
        Err(HealthEvidenceError::InvalidSource)
    } else {
        Ok(())
    }
}

pub(super) fn validate_event_arn(value: &str) -> Result<(), HealthEvidenceError> {
    if value.is_empty() {
        return Err(HealthEvidenceError::EmptyEventArn);
    }
    if value.len() > MAX_EVENT_ARN_BYTES {
        return Err(HealthEvidenceError::EventArnTooLong);
    }
    let mut fields = value.split(':');
    let valid = fields.next() == Some("arn")
        && fields.next().is_some_and(valid_partition)
        && fields.next() == Some("health")
        && fields.next().is_some_and(valid_arn_region)
        && fields.next().is_some_and(valid_arn_account)
        && fields.next().is_some_and(valid_event_resource)
        && fields.next().is_none();
    if valid {
        Ok(())
    } else {
        Err(HealthEvidenceError::InvalidEventArn)
    }
}

fn valid_arn_region(value: &str) -> bool {
    value.is_empty()
        || (Region::is_valid(value) && !value.as_bytes().windows(2).any(|pair| pair == b"--"))
}

fn valid_arn_account(value: &str) -> bool {
    value.is_empty() || AccountId::is_valid(value)
}

fn valid_partition(value: &str) -> bool {
    if value == "aws" {
        return true;
    }
    let Some(suffix) = value.strip_prefix("aws-") else {
        return false;
    };
    let mut parts = suffix.split('-');
    let valid_first = parts.next().is_some_and(valid_partition_suffix);
    let valid_second = match parts.next() {
        Some(part) => valid_partition_suffix(part),
        None => true,
    };
    valid_first && valid_second && parts.next().is_none()
}

fn valid_partition_suffix(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_lowercase())
}

fn valid_event_resource(value: &str) -> bool {
    let Some(present_value) = value.strip_prefix("event/") else {
        return false;
    };
    match present_value.split_once('/') {
        None => valid_compact_event_id(present_value),
        Some((service, rest)) => rest.split_once('/').is_some_and(|(event_code, event_id)| {
            valid_event_component(service)
                && valid_event_component(event_code)
                && valid_event_component(event_id)
        }),
    }
}

fn valid_compact_event_id(value: &str) -> bool {
    let Some((event_prefix, id_suffix)) = value
        .strip_prefix("AWS_")
        .and_then(|rest| rest.rsplit_once('_'))
    else {
        return false;
    };
    let Some((service, event_code)) = event_prefix.split_once('_') else {
        return false;
    };
    !id_suffix.is_empty()
        && id_suffix.bytes().all(|byte| byte.is_ascii_digit())
        && service
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_uppercase)
        && service
            .bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit())
        && event_code
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_uppercase)
        && event_code.split('_').all(|word| {
            !word.is_empty()
                && word
                    .bytes()
                    .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit())
        })
}

fn valid_event_component(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
}

#[cfg(test)]
mod tests {
    use super::super::{
        HealthEventCategory, HealthEventRecord, HealthEventRecordInput, HealthEventStatus,
        HealthEvidenceError, ScheduledChange, parse_health_change,
    };
    use inventory_core::inventory::Region;

    fn scheduled_record(
        arn: &str,
        region: Region,
    ) -> Result<HealthEventRecord, HealthEvidenceError> {
        HealthEventRecord::new(HealthEventRecordInput {
            event_arn: String::from(arn),
            source_id: String::from("health:record:1"),
            category: HealthEventCategory::ScheduledChange,
            status: HealthEventStatus::Scheduled,
            region,
            start: String::from("2026-08-27T13:19:03Z"),
            end: None,
        })
    }

    #[test]
    fn scheduled_change_retains_documented_arn_forms() -> Result<(), Box<dyn std::error::Error>> {
        for arn in [
            "arn:aws:health:us-east-1::event/AWS_EC2_INSTANCE_RETIREMENT_SCHEDULED_90353408594353983",
            "arn:aws:health:us-east-1::event/AWS_EC2_SYSTEM_MAINTENANCE_EVENT_123",
            "arn:aws:health:us-east-1::event/AWS_RDS_MAINTENANCE_123",
            "arn:aws:health:us-east-1::event/EC2/TYPE/ABC123-DEF456",
        ] {
            let record = scheduled_record(arn, Region::parse("us-east-1")?)?;
            let retained = parse_health_change(record)?;
            assert_eq!(retained.as_ref().map(ScheduledChange::event_arn), Some(arn));
        }

        let lambda_arn =
            "arn:aws:health:us-west-2::event/AWS_LAMBDA_PLANNED_LIFECYCLE_EVENT_90353408594353980";
        let record = scheduled_record(lambda_arn, Region::parse("us-west-2")?)?;
        let retained = parse_health_change(record)?;
        assert_eq!(
            retained.as_ref().map(ScheduledChange::event_arn),
            Some(lambda_arn)
        );
        Ok(())
    }

    #[test]
    fn scheduled_record_accepts_the_1600_byte_arn_limit() {
        let prefix = "arn:aws:health:us-east-1::event/EC2/TYPE/";
        let arn = format!(
            "{prefix}{}",
            "x".repeat(super::MAX_EVENT_ARN_BYTES - prefix.len())
        );
        assert_eq!(arn.len(), super::MAX_EVENT_ARN_BYTES);
        assert!(scheduled_record(&arn, Region::Global).is_ok());
    }

    #[test]
    fn scheduled_record_accepts_supported_region_and_account_forms() {
        for arn in [
            "arn:aws:health:::event/EC2/TYPE/ID",
            "arn:aws:health:global::event/EC2/TYPE/ID",
            "arn:aws-us-gov:health:us-gov-west-1::event/EC2/TYPE/ID",
            "arn:aws-cn:health:cn-north-1::event/EC2/TYPE/ID",
            "arn:aws-iso:health:us-iso-east-1::event/EC2/TYPE/ID",
            "arn:aws-iso-b:health:us-isob-east-1::event/EC2/TYPE/ID",
            "arn:aws:health:us-east-1:123456789012:event/EC2/TYPE/ID",
        ] {
            assert!(scheduled_record(arn, Region::Global).is_ok(), "{arn}");
        }
    }

    #[test]
    fn scheduled_record_rejects_malformed_event_arns() {
        for arn in [
            "arn:aws:ec2:us-west-2::event/EC2/TYPE/ID",
            "arn:aws:health:us-east-1::event/EC2/TYPE",
            "arn:aws:health:us-east-1::event/EC2/TYPE/",
            "arn:aws:health:us-east-1::event/EC2/TYPE/ID/extra",
            "arn:aws:health:us-east-1::event/AWS_EC2_INSTANCE_RETIREMENT_SCHEDULED",
            "arn:aws:health:us-east-1::event/AWS_EC2_INSTANCE_RETIREMENT_SCHEDULED_",
            "arn:aws:health:us-east-1::event/AWS_EC2_INSTANCE_RETIREMENT_SCHEDULED_123x",
            "arn:aws:health:us-east-1::event/AWS_EC2_INSTANCE__RETIREMENT_123",
            "arn:aws:health:us-east-1::event/AWS_EC2_123",
            "arn:aws:health:us-east-1::event/AWS_LAMBDA_PLANNED_LIFECYCLE_EVENT_",
            "arn:aws:health:us-east-1::event/AWS_LAMBDA_PLANNED__EVENT_123",
            "arn:aws:health:us-east-1::event/AWS__PLANNED_LIFECYCLE_EVENT_123",
            "arn:aws:health:us-east-1::event/AWS_LAMBDA_PLANNED_LIFECYCLE_EVENT_123x",
            "arn:aws:health:us west:bogus:event/EC2/TYPE/ID",
            "arn:aws:health:us--west-2::event/EC2/TYPE/ID",
            "arn:aws:health:us-east-1:12345678901:event/EC2/TYPE/ID",
            "arn:aws:health:us-east-1:12345678901x:event/EC2/TYPE/ID",
            "arn:aws:health:us-east-1:1234567890123:event/EC2/TYPE/ID",
        ] {
            assert_eq!(
                scheduled_record(arn, Region::Global),
                Err(HealthEvidenceError::InvalidEventArn),
                "{arn}"
            );
        }
    }
}
