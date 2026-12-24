#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
pub open spec fn complete_90d_spec(lookback_days: i128) -> bool {
    lookback_days == 90
}

pub open spec fn inventory_destination_value_spec(
    object_count: u64,
    active_config: bool,
    active_report_destination: bool,
    retention_inactive: bool,
) -> bool {
    object_count == 0 && !active_config && !active_report_destination && retention_inactive
}

pub open spec fn analytics_exports_value_spec(
    exports_generated: u64,
    consumer_reads: u64,
    registered_consumers: u64,
    retention_inactive: bool,
) -> bool {
    exports_generated > 0 && consumer_reads == 0 && registered_consumers == 0 && retention_inactive
}

pub open spec fn inventory_destination_assessment_spec(
    listing_complete: bool,
    lookback_days: i128,
    object_count: Option<u64>,
    configuration_history_complete_90d: bool,
    active_config: Option<bool>,
    active_report_destination: Option<bool>,
    retention_inactive: Option<bool>,
) -> Option<bool> {
    if !listing_complete || lookback_days != 90 || object_count.is_none()
        || !configuration_history_complete_90d || active_config.is_none()
        || active_report_destination.is_none() || retention_inactive.is_none()
    { None }
    else if active_config == Some(true) || active_report_destination == Some(true)
        || object_count != Some(0) || retention_inactive == Some(false)
    { Some(false) }
    else { Some(true) }
}

pub open spec fn analytics_exports_assessment_spec(
    access_logs_complete: bool,
    lookback_days: i128,
    exports_generated: Option<u64>,
    consumer_reads: Option<u64>,
    registered_consumer_scope_complete_90d: bool,
    registered_consumers: Option<u64>,
    retention_inactive: Option<bool>,
) -> Option<bool> {
    if !access_logs_complete || lookback_days != 90 || exports_generated.is_none()
        || consumer_reads.is_none() || !registered_consumer_scope_complete_90d
        || registered_consumers.is_none() || retention_inactive.is_none()
    { None }
    else if consumer_reads != Some(0) || exports_generated == Some(0)
        || registered_consumers != Some(0) || retention_inactive == Some(false)
    { Some(false) }
    else { Some(true) }
}
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == complete_90d_spec(lookback_days)))]
#[cfg_attr(flux, flux::sig(fn(lookback_days: i128) -> bool[lookback_days == 90]))]
pub fn complete_90d(lookback_days: i128) -> bool {
    lookback_days == 90
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == inventory_destination_value_spec(object_count, active_config, active_report_destination, retention_inactive)
))]
#[cfg_attr(flux, flux::sig(fn(object_count: u64, active_config: bool, active_report_destination: bool, retention_inactive: bool) -> bool[object_count == 0 && !active_config && !active_report_destination && retention_inactive]))]
pub fn inventory_destination_value(
    object_count: u64,
    active_config: bool,
    active_report_destination: bool,
    retention_inactive: bool,
) -> bool {
    object_count == 0 && !active_config && !active_report_destination && retention_inactive
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == analytics_exports_value_spec(exports_generated, consumer_reads, registered_consumers, retention_inactive)
))]
#[cfg_attr(flux, flux::sig(fn(exports_generated: u64, consumer_reads: u64, registered_consumers: u64, retention_inactive: bool) -> bool[exports_generated > 0 && consumer_reads == 0 && registered_consumers == 0 && retention_inactive]))]
pub fn analytics_exports_value(
    exports_generated: u64,
    consumer_reads: u64,
    registered_consumers: u64,
    retention_inactive: bool,
) -> bool {
    exports_generated > 0 && consumer_reads == 0 && registered_consumers == 0 && retention_inactive
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == inventory_destination_assessment_spec(listing_complete, lookback_days, object_count, configuration_history_complete_90d, active_config, active_report_destination, retention_inactive)
))]
pub fn inventory_destination_assessment(
    listing_complete: bool,
    lookback_days: i128,
    object_count: Option<u64>,
    configuration_history_complete_90d: bool,
    active_config: Option<bool>,
    active_report_destination: Option<bool>,
    retention_inactive: Option<bool>,
) -> Option<bool> {
    if !listing_complete
        || !complete_90d(lookback_days)
        || object_count.is_none()
        || !configuration_history_complete_90d
        || active_config.is_none()
        || active_report_destination.is_none()
        || retention_inactive.is_none()
    {
        None
    } else {
        match (
            object_count,
            active_config,
            active_report_destination,
            retention_inactive,
        ) {
            (Some(objects), Some(config), Some(report), Some(retention)) => Some(
                inventory_destination_value(objects, config, report, retention),
            ),
            _ => None,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == analytics_exports_assessment_spec(access_logs_complete, lookback_days, exports_generated, consumer_reads, registered_consumer_scope_complete_90d, registered_consumers, retention_inactive)
))]
pub fn analytics_exports_assessment(
    access_logs_complete: bool,
    lookback_days: i128,
    exports_generated: Option<u64>,
    consumer_reads: Option<u64>,
    registered_consumer_scope_complete_90d: bool,
    registered_consumers: Option<u64>,
    retention_inactive: Option<bool>,
) -> Option<bool> {
    if !access_logs_complete
        || !complete_90d(lookback_days)
        || exports_generated.is_none()
        || consumer_reads.is_none()
        || !registered_consumer_scope_complete_90d
        || registered_consumers.is_none()
        || retention_inactive.is_none()
    {
        None
    } else {
        match (
            exports_generated,
            consumer_reads,
            registered_consumers,
            retention_inactive,
        ) {
            (Some(exports), Some(reads), Some(consumers), Some(retention)) => Some(
                analytics_exports_value(exports, reads, consumers, retention),
            ),
            _ => None,
        }
    }
}
