macro_rules! cbor_errors {
    ($error:ty, $invalid:ident) => {
        impl<E> From<minicbor::encode::Error<E>> for $error {
            fn from(_: minicbor::encode::Error<E>) -> Self {
                Self::Encode
            }
        }

        impl From<minicbor::decode::Error> for $error {
            fn from(_: minicbor::decode::Error) -> Self {
                Self::$invalid
            }
        }
    };
}

mod base;
mod codec;
mod compatibility;
pub mod s01;
pub mod s02;
pub mod s03;
pub mod s04;
pub mod s05;
pub mod s06;
pub mod s07;
pub mod s08;
pub mod s09;
pub mod s10;
pub mod s11;
pub mod s12;
pub mod s13;
pub mod s14;
pub mod s15;
pub mod s16;
pub mod s17;
pub mod s18;
pub mod s19;
pub mod snap;

pub use base::{IdentityMismatch, SnapshotIdentity};
