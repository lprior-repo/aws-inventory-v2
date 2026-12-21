//! Flux contracts are attached to the same production decision core.

#[path = "../../crates/assessment/src/waste/wother06.rs"]
mod wother06;

#[cfg_attr(flux, flux::sig(fn(value: i64) -> bool{v: v == (value == 0)}))]
pub fn production_mq_threshold_is_exact_for_every_i64(value: i64) -> bool {
    wother06::signal_is_idle_for_check(wother06::CheckId::UnusedMqBroker, value)
}

#[cfg_attr(flux, flux::sig(fn(value: i64) -> bool{v: v == (value >= 0 && value <= 1_000)}))]
pub fn production_docdb_threshold_is_exact_for_every_milli_percent(value: i64) -> bool {
    wother06::signal_is_idle_for_check(wother06::CheckId::IdleDocumentDbCluster, value)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn mq_exact_zero_is_idle() -> bool {
    wother06::signal_is_idle_for_check(wother06::CheckId::UnusedMqBroker, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn mq_one_connection_is_active() -> bool {
    !wother06::signal_is_idle_for_check(wother06::CheckId::UnusedMqBroker, 1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn docdb_exact_one_percent_is_idle() -> bool {
    wother06::signal_is_idle_for_check(wother06::CheckId::IdleDocumentDbCluster, 1_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn docdb_adjacent_above_one_percent_is_active() -> bool {
    !wother06::signal_is_idle_for_check(wother06::CheckId::IdleDocumentDbCluster, 1_001)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn negative_mq_connection_is_inadmissible() -> bool {
    !wother06::signal_is_idle_for_check(wother06::CheckId::UnusedMqBroker, -1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn negative_docdb_cpu_is_inadmissible() -> bool {
    !wother06::signal_is_idle_for_check(wother06::CheckId::IdleDocumentDbCluster, -1)
}
