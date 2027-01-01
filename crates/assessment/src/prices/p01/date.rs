#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub struct PriceDate {
    pub(super) year: u16,
    pub(super) month: u8,
    pub(super) day: u8,
}

#[cfg(inventory_verus)]
verus! {
    impl PriceDate {
        pub closed spec fn parts(&self) -> (u16, u8, u8) {
            (self.year, self.month, self.day)
        }
        pub open spec fn ordered_key(&self) -> int {
            self.parts().0 * 10000 + self.parts().1 * 100 + self.parts().2
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
impl PriceDate {
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.parts().0,))]
    #[must_use]
    pub const fn year(self) -> u16 {
        self.year
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.parts().1,))]
    #[must_use]
    pub const fn month(self) -> u8 {
        self.month
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.parts().2,))]
    #[must_use]
    pub const fn day(self) -> u8 {
        self.day
    }
}
