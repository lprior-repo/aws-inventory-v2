#[cfg(inventory_verus)]
use vstd::prelude::*;

macro_rules! parquet_codes {
    ($($item:item)*) => {
        $(
            #[cfg(inventory_verus)]
            verus! { $item }
            #[cfg(not(inventory_verus))]
            $item
        )*
    };
}

parquet_codes! {
    pub const MAX_SCHEMA_COLUMNS: usize = 64;
    pub const MAX_PARQUET_BATCH_ROWS: usize = 4096;
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn unknown_field_is_nullable_spec(nullable: bool, unknown_capable: bool) -> bool {
        !unknown_capable || nullable
    }

    pub open spec fn bounded_count_spec(count: usize, maximum: usize) -> bool {
        count <= maximum
    }
}

#[cfg_attr(
    flux,
    flux::sig(fn(nullable: bool, unknown_capable: bool) -> bool[!unknown_capable || nullable])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(valid => ensures
        valid == unknown_field_is_nullable_spec(nullable, unknown_capable)
        && ((unknown_capable && !nullable) ==> !valid)
    )
)]
pub(crate) fn unknown_field_is_nullable(nullable: bool, unknown_capable: bool) -> bool {
    !unknown_capable || nullable
}

#[cfg_attr(flux, flux::sig(fn(count: usize, maximum: usize) -> bool[count <= maximum]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(admitted => ensures admitted == bounded_count_spec(count, maximum))
)]
pub(crate) fn column_count_admitted(count: usize, maximum: usize) -> bool {
    count <= maximum
}

#[cfg_attr(flux, flux::sig(fn(count: usize, maximum: usize) -> bool[count <= maximum]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(admitted => ensures admitted == bounded_count_spec(count, maximum))
)]
pub(crate) fn batch_row_count_admitted(count: usize, maximum: usize) -> bool {
    count <= maximum
}

#[cfg_attr(flux, flux::sig(fn(share_safe_request: bool) -> bool[!share_safe_request]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures admitted == !share_safe_request))]
pub(crate) fn private_projection_admitted(share_safe_request: bool) -> bool {
    !share_safe_request
}

#[cfg(inventory_verus)]
verus! {
    fn verify_nullable_gate(nullable: bool, unknown_capable: bool) {
        let valid = unknown_field_is_nullable(nullable, unknown_capable);
        proof {
            assert(valid == (!unknown_capable || nullable));
            if unknown_capable && !nullable {
                assert(!valid);
            }
        }
    }

    fn verify_count_gates(count: usize, maximum: usize) {
        let columns_admitted = column_count_admitted(count, maximum);
        let rows_admitted = batch_row_count_admitted(count, maximum);
        proof {
            assert(columns_admitted == (count <= maximum));
            assert(rows_admitted == (count <= maximum));
        }
    }
}
