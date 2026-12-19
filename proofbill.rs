#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::prelude::*;

// Resolve bill.rs's `use crate::prices::p01::{Currency, Money, PriceError}` and
// cur2_adapter.rs's `use crate::prices::p01::{Currency, DecimalScaled, Money,
// PriceError, parse_decimal}`. Point the real prices/p01.rs stripped harness copy
// at the crate root, then alias it as prices::p01.
#[path = "proof_prices_p01.rs"]
pub mod prices_p01_file;
pub mod prices {
    pub use crate::prices_p01_file as p01;
}

// finance::cur_line, finance::cur2_adapter and finance::bill each resolve bill.rs's
// `use crate::finance::...` imports. The stripped copies carry #[path] attrs to the
// real submodule sources (bill/decision.rs, bill/source_identity.rs,
// cur2_adapter/decision.rs, cur2_adapter/pipeline.rs), which resolve relative to
// their real directories.
#[path = "proof_cur_line.rs"]
pub mod cur_line_file;
#[path = "proof_cur2_adapter.rs"]
pub mod cur2_adapter_file;
#[path = "proof_bill.rs"]
pub mod bill_file;

pub mod finance {
    pub mod cur_line {
        pub use crate::cur_line_file::*;
    }
    pub mod cur2_adapter {
        pub use crate::cur2_adapter_file::*;
    }
    pub mod bill {
        pub use crate::bill_file::*;
    }
}

// cur2_adapter.rs's `mod reservation` imports inventory_core::inventory::RegionId for
// region validation. Stand in the identifier! macro's RegionId with the same surface.
pub mod inventory_core {
    pub mod inventory {
        pub struct RegionId;

        impl RegionId {
            pub fn is_valid(value: &str) -> bool {
                !value.is_empty()
                    && value
                        .chars()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
            }
        }
    }
}

// bill/source_identity.rs hashes source rows with sha2. It carries no Verus attributes,
// so an opaque stub matching the Digest surface (update(AsRef<[u8]>), finalize().into())
// is enough for the exec build.
pub mod sha2 {
    pub trait Digest {
        type Output;
        fn new() -> Self;
        fn update<B: AsRef<[u8]>>(&mut self, bytes: B);
        fn finalize(self) -> Self::Output;
    }

    pub struct Sha256;
    pub struct Sha256Digest([u8; 32]);

    impl From<Sha256Digest> for [u8; 32] {
        fn from(digest: Sha256Digest) -> [u8; 32] {
            digest.0
        }
    }

    impl Digest for Sha256 {
        type Output = Sha256Digest;
        fn new() -> Self {
            Sha256
        }
        fn update<B: AsRef<[u8]>>(&mut self, _bytes: B) {}
        fn finalize(self) -> Self::Output {
            Sha256Digest([0u8; 32])
        }
    }
}