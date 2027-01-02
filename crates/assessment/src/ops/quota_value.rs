use std::hash::{Hash, Hasher};

use inventory_core::inventory::{AccountId, Region};
use thiserror::Error;

#[cfg(inventory_verus)]
use vstd::prelude::*;

mod decision;
#[cfg(kani)]
mod proofs;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct QuotaCode(String);

impl QuotaCode {
    pub fn parse(value: &str) -> Result<Self, QuotaInputError> {
        if !valid_code(value) {
            return Err(QuotaInputError::InvalidCode);
        }
        Ok(Self(value.to_owned()))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct QuotaUnit(String);

impl QuotaUnit {
    pub fn parse(value: &str) -> Result<Self, QuotaInputError> {
        if !valid_unit(value) {
            return Err(QuotaInputError::InvalidUnit);
        }
        Ok(Self(value.to_owned()))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug)]
pub struct QuotaQuantity {
    coefficient: u128,
    scale: u8,
}

impl PartialEq for QuotaQuantity {
    fn eq(&self, other: &Self) -> bool {
        self.numeric_parts() == other.numeric_parts()
    }
}

impl Eq for QuotaQuantity {}

impl Hash for QuotaQuantity {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.numeric_parts().hash(state);
    }
}

impl QuotaQuantity {
    pub fn parse(text: &str) -> Result<Self, QuotaInputError> {
        if !decision::within_input_bound(text.len()) {
            return Err(QuotaInputError::InvalidQuantity);
        }
        let mut state = QuantityParseState::default();
        for byte in text.bytes() {
            state.push(byte)?;
        }
        state.finish()
    }

    #[cfg(inventory_verus)]
    verus! {
        pub closed spec fn repr(self) -> (u128, u8) {
            (self.coefficient, self.scale)
        }
    }

    #[cfg_attr(inventory_verus, verus_spec(value => ensures value == self.repr().0))]
    #[must_use]
    pub fn coefficient(&self) -> u128 {
        self.coefficient
    }

    #[cfg_attr(inventory_verus, verus_spec(value => ensures value == self.repr().1))]
    #[must_use]
    pub fn scale(&self) -> u8 {
        self.scale
    }

    fn numeric_parts(&self) -> (u128, u8) {
        let mut coefficient = self.coefficient;
        let mut scale = self.scale;
        while scale > 0 {
            let Some(remainder) = coefficient.checked_rem(10) else {
                break;
            };
            if remainder != 0 {
                break;
            }
            let Some(reduced) = coefficient.checked_div(10) else {
                break;
            };
            let Some(reduced_scale) = scale.checked_sub(1) else {
                break;
            };
            coefficient = reduced;
            scale = reduced_scale;
        }
        (coefficient, scale)
    }
}

#[derive(Default)]
struct QuantityParseState {
    coefficient: u128,
    digits: u32,
    scale: u32,
    fractional: bool,
    saw_point: bool,
}

impl QuantityParseState {
    fn push(&mut self, byte: u8) -> Result<(), QuotaInputError> {
        if decision::is_ascii_digit(byte) {
            self.push_digit(byte)
        } else if decision::is_decimal_point(byte) {
            self.push_point()
        } else {
            Err(QuotaInputError::InvalidQuantity)
        }
    }

    fn push_digit(&mut self, byte: u8) -> Result<(), QuotaInputError> {
        if !decision::within_digit_limit(self.digits) {
            return Err(QuotaInputError::InvalidQuantity);
        }
        if self.fractional && !decision::within_scale_limit(self.scale) {
            return Err(QuotaInputError::InvalidQuantity);
        }
        let digit = u128::from(
            byte.checked_sub(b'0')
                .ok_or(QuotaInputError::InvalidQuantity)?,
        );
        self.coefficient = self
            .coefficient
            .checked_mul(10)
            .and_then(|shifted| shifted.checked_add(digit))
            .ok_or(QuotaInputError::InvalidQuantity)?;
        self.digits = self
            .digits
            .checked_add(1)
            .ok_or(QuotaInputError::InvalidQuantity)?;
        if self.fractional {
            self.scale = self
                .scale
                .checked_add(1)
                .ok_or(QuotaInputError::InvalidQuantity)?;
        }
        Ok(())
    }

    fn push_point(&mut self) -> Result<(), QuotaInputError> {
        if self.saw_point || self.digits == 0 {
            return Err(QuotaInputError::InvalidQuantity);
        }
        self.saw_point = true;
        self.fractional = true;
        Ok(())
    }

    fn finish(self) -> Result<QuotaQuantity, QuotaInputError> {
        if self.digits == 0 || (self.saw_point && self.scale == 0) {
            return Err(QuotaInputError::InvalidQuantity);
        }
        let scale = u8::try_from(self.scale).map_err(|_| QuotaInputError::InvalidQuantity)?;
        Ok(QuotaQuantity {
            coefficient: self.coefficient,
            scale,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuotaUsage {
    Known(QuotaQuantity),
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuotaSnapshotRecord<'a> {
    pub code: &'a str,
    pub account: &'a str,
    pub region: &'a str,
    pub limit: &'a str,
    pub usage: Option<&'a str>,
    pub unit: &'a str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuotaValue {
    pub code: QuotaCode,
    pub account: AccountId,
    pub region: Region,
    pub limit: QuotaQuantity,
    pub usage: QuotaUsage,
    pub unit: QuotaUnit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum QuotaInputError {
    #[error("quota code is malformed")]
    InvalidCode,
    #[error("quota account is malformed")]
    InvalidAccount,
    #[error("quota region is malformed")]
    InvalidRegion,
    #[error("quota unit is malformed")]
    InvalidUnit,
    #[error("quota quantity is negative, nonnumeric, or outside exact bounds")]
    InvalidQuantity,
}

pub fn parse_quota_value(input: &QuotaSnapshotRecord<'_>) -> Result<QuotaValue, QuotaInputError> {
    let code = QuotaCode::parse(input.code)?;
    let account = AccountId::parse(input.account).map_err(|_| QuotaInputError::InvalidAccount)?;
    let region = Region::parse(input.region).map_err(|_| QuotaInputError::InvalidRegion)?;
    let unit = QuotaUnit::parse(input.unit)?;
    let limit = QuotaQuantity::parse(input.limit)?;
    let present = input.usage.is_some();
    let usage = if decision::usage_is_known(present) {
        QuotaUsage::Known(QuotaQuantity::parse(
            input.usage.ok_or(QuotaInputError::InvalidQuantity)?,
        )?)
    } else {
        QuotaUsage::Unknown
    };
    Ok(QuotaValue {
        code,
        account,
        region,
        limit,
        usage,
        unit,
    })
}

fn valid_code(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphanumeric)
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
}

fn valid_unit(value: &str) -> bool {
    !value.is_empty() && value.len() <= 64 && value.bytes().all(|byte| (33..=126).contains(&byte))
}
