#[cfg(flux)]
extern crate flux_alloc;
#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(not(inventory_verus))]
pub(crate) const ACCESS_RELATION: u8 = 1;
#[cfg(not(inventory_verus))]
pub(crate) const REPLICATION_RELATION: u8 = 2;
#[cfg(not(inventory_verus))]
pub(crate) const UNSUPPORTED_RELATION: u8 = 3;

#[cfg(inventory_verus)]
verus! {
    pub(crate) const ACCESS_RELATION: u8 = 1;
    pub(crate) const REPLICATION_RELATION: u8 = 2;
    pub(crate) const UNSUPPORTED_RELATION: u8 = 3;

    pub open spec fn is_access_relation_spec(relation: &str) -> bool {
        relation@ =~= "ACCESSES"@
    }

    pub open spec fn is_replication_relation_spec(relation: &str) -> bool {
        relation@ =~= "REPLICATES_FROM"@
    }

    pub open spec fn classify_data_relation_spec(
        relation: &str,
        source_store: bool,
        target_store: bool,
    ) -> u8 {
        if is_access_relation_spec(relation) && (source_store || target_store) {
            1u8
        } else if is_replication_relation_spec(relation) && source_store && target_store {
            2u8
        } else if is_access_relation_spec(relation) || is_replication_relation_spec(relation) {
            3u8
        } else {
            0
        }
    }

    pub open spec fn observed_data_edge_admitted_spec(
        relation: &str,
        source_store: bool,
        target_store: bool,
        observed_edge: bool,
    ) -> bool {
        observed_edge
            && ((is_access_relation_spec(relation) && (source_store || target_store))
                || (is_replication_relation_spec(relation) && source_store && target_store))
    }
}

#[cfg_attr(flux, flux::sig(fn(&str) -> bool))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(access => ensures
    access == is_access_relation_spec(relation),
))]
pub(crate) fn is_access_relation(relation: &str) -> bool {
    relation == "ACCESSES"
}

#[cfg_attr(flux, flux::sig(fn(&str) -> bool))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(replication => ensures
    replication == is_replication_relation_spec(relation),
))]
pub(crate) fn is_replication_relation(relation: &str) -> bool {
    relation == "REPLICATES_FROM"
}

#[cfg_attr(flux, flux::sig(fn(
    _relation: &str,
    source_store: bool,
    target_store: bool,
) -> bool{v: v => source_store && target_store}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (is_replication_relation_spec(relation) && source_store && target_store),
))]
pub(crate) fn store_replication_admitted(
    relation: &str,
    source_store: bool,
    target_store: bool,
) -> bool {
    is_replication_relation(relation) && source_store && target_store
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if is_replication_relation_spec(relation) && source_store && target_store {
        edge
    } else {
        None
    },
))]
pub(crate) fn project_replication_edge<T: Copy>(
    relation: &str,
    source_store: bool,
    target_store: bool,
    edge: Option<T>,
) -> Option<T> {
    if !store_replication_admitted(relation, source_store, target_store) {
        return None;
    }
    edge
}
#[cfg_attr(flux, flux::sig(fn(
    _relation: &str,
    _source_store: bool,
    _target_store: bool,
    observed_edge: bool,
) -> bool{v: v => observed_edge}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == observed_data_edge_admitted_spec(
        relation,
        source_store,
        target_store,
        observed_edge,
    ),
))]
pub(crate) fn observed_data_edge_admitted(
    relation: &str,
    source_store: bool,
    target_store: bool,
    observed_edge: bool,
) -> bool {
    observed_edge
        && ((is_access_relation(relation) && (source_store || target_store))
            || store_replication_admitted(relation, source_store, target_store))
}

#[cfg_attr(flux, flux::sig(fn(_relation: &str, _source_store: bool, _target_store: bool) -> u8{v: v <= 3}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(classification => ensures
    classification == classify_data_relation_spec(relation, source_store, target_store),
))]
pub(crate) fn classify_data_relation(
    relation: &str,
    source_store: bool,
    target_store: bool,
) -> u8 {
    if is_access_relation(relation) {
        if source_store || target_store {
            ACCESS_RELATION
        } else {
            UNSUPPORTED_RELATION
        }
    } else if is_replication_relation(relation) {
        if source_store && target_store {
            REPLICATION_RELATION
        } else {
            UNSUPPORTED_RELATION
        }
    } else {
        0
    }
}

