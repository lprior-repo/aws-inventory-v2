use super::{Currency, Money, PriceError};
#[cfg(inventory_verus)]
use vstd::{prelude::*, string::StringSliceAdditionalSpecFns};

#[cfg(inventory_verus)]
verus! {
    impl Currency {
        pub open spec fn valid_text(value: &str) -> bool {
            let bytes = value.spec_bytes();
            bytes.len() == 3 && 65 <= bytes[0] <= 90
                && 65 <= bytes[1] <= 90 && 65 <= bytes[2] <= 90
        }

        pub(crate) closed spec fn parsed_text(value: &str) -> Result<Self, PriceError> {
            let bytes = value.spec_bytes();
            if Self::valid_text(value) {
                Ok(Self([bytes[0], bytes[1], bytes[2]]))
            } else {
                Err(PriceError::InvalidCurrency)
            }
        }
    }

    impl Money {
        pub closed spec fn from_parts(minor: i128, currency: Currency) -> Self {
            Self { minor, currency }
        }

        pub closed spec fn units(self) -> i128 {
            self.minor
        }

        pub closed spec fn denomination(self) -> Currency {
            self.currency
        }

        pub(crate) proof fn from_parts_projections(minor: i128, currency: Currency)
            ensures Self::from_parts(minor, currency).units() == minor,
                Self::from_parts(minor, currency).denomination() == currency,
        {}
    }
}

impl Currency {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == Self::parsed_text(value),
        result.is_ok() == Self::valid_text(value),
    ))]
    pub fn parse(value: &str) -> Result<Self, PriceError> {
        let bytes = value.as_bytes();
        let error = PriceError::InvalidCurrency;
        if bytes.len() != 3 {
            return Err(error);
        }
        let first = *bytes.get(0).ok_or(error)?;
        let second = *bytes.get(1).ok_or(error)?;
        let third = *bytes.get(2).ok_or(error)?;
        if matches!(first, b'A'..=b'Z')
            && matches!(second, b'A'..=b'Z')
            && matches!(third, b'A'..=b'Z')
        {
            Ok(Self([first, second, third]))
        } else {
            Err(error)
        }
    }

    pub const USD: Self = Self(*b"USD");
    pub const EUR: Self = Self(*b"EUR");

    pub const fn code(self) -> [u8; 3] {
        self.0
    }
}

impl Money {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == Self::from_parts(minor, currency),))]
    pub const fn new(minor: i128, currency: Currency) -> Self {
        Self { minor, currency }
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.units(),))]
    pub const fn scaled_units(self) -> i128 {
        self.minor
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.denomination(),))]
    pub const fn currency(self) -> Currency {
        self.currency
    }
}
