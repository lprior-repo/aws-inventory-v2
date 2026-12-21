//! Exact AWS Price List resolution for RDS instance-month rates.
use super::RdsRates;
use crate::prices::p01::{Currency, DecimalScaled, Unit, UsageQuantity, price_quantity};
use crate::prices::rate::{RateQuery, resolve_rate};
use inventory_core::inventory::ResourceKey;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RdsPriceAuthority {
    resource: ResourceKey,
    region: String,
    sku: String,
    dimensions: Vec<(String, String)>,
    currency: [u8; 3],
    unit: crate::prices::p01::Unit,
    rate_date: crate::prices::p01::PriceDate,
    index_date: crate::prices::p01::PriceDate,
    assessment_date: crate::prices::p01::PriceDate,
    index_sha256: [u8; 32],
    monthly_usd_micros: i128,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RdsPriceError {
    RegionMismatch,
    WrongResourceKind,
    WrongProductFamily,
    MissingInstanceType,
    PriceIndexFromFuture,
    UnresolvedOffer,
    WrongCurrencyOrUnit,
    InvalidMonthlyConversion,
}

impl RdsRates {
    /// Resolve the exact current regional RDS offer and bind it to one resource.
    /// The index must be the caller's current AWS Price List index; `at` is the
    /// assessment instant, and SKU plus dimensions are exact index selectors.
    pub fn from_price_index(
        index: &crate::prices::p02::PriceIndex,
        resource: &ResourceKey,
        sku: &str,
        dimensions: &[(&str, &str)],
        dimension_code: &str,
        at: crate::prices::p02::PriceInstant,
    ) -> Result<Self, RdsPriceError> {
        if resource.kind.as_str() != "AWS::RDS::DBInstance" {
            return Err(RdsPriceError::WrongResourceKind);
        }
        if index.region().as_str() != resource.region.as_str() {
            return Err(RdsPriceError::RegionMismatch);
        }
        if index.source_date() > at.date() {
            return Err(RdsPriceError::PriceIndexFromFuture);
        }
        if dimensions
            .iter()
            .any(|(key, value)| *key == "instanceType" && value.is_empty())
            || !dimensions
                .iter()
                .any(|(key, value)| *key == "instanceType" && !value.is_empty())
        {
            return Err(RdsPriceError::MissingInstanceType);
        }
        let dimension_names_unique = dimensions.iter().enumerate().all(|(index, (key, _))| {
            dimensions
                .iter()
                .skip(index + 1)
                .all(|(other_key, _)| key != other_key)
        });
        if !dimension_names_unique {
            return Err(RdsPriceError::UnresolvedOffer);
        }
        let supplied_region = dimensions
            .iter()
            .find(|(key, _)| *key == "regionCode")
            .map(|(_, value)| *value);
        if supplied_region != Some(resource.region.as_str()) {
            return Err(RdsPriceError::RegionMismatch);
        }
        let resolved = resolve_rate(
            index,
            RateQuery {
                region: index.region(),
                sku,
                dimensions,
                term_type: "OnDemand",
                dimension_code,
                currency: Currency::USD,
                at,
                tier: 0,
            },
        )
        .map_err(|_| RdsPriceError::UnresolvedOffer)?;
        let offer = resolved.offer();
        if offer.product_family() != Some("Database Instance") {
            return Err(RdsPriceError::WrongProductFamily);
        }
        let exact_dimensions = dimensions.len() == offer.dimensions().len()
            && dimensions.iter().all(|(key, value)| {
                offer
                    .dimensions()
                    .iter()
                    .any(|(selected_key, selected_value)| {
                        selected_key == key && selected_value == value
                    })
            });
        if !exact_dimensions {
            return Err(RdsPriceError::UnresolvedOffer);
        }
        let rate = resolved
            .rate()
            .as_rate()
            .ok_or(RdsPriceError::WrongCurrencyOrUnit)?;
        if rate.amount().currency() != Currency::USD || rate.unit() != Unit::Hours {
            return Err(RdsPriceError::WrongCurrencyOrUnit);
        }
        let month = UsageQuantity::new(
            Unit::Hours,
            DecimalScaled::from_scaled(730_i128 * 10_000_000_000),
        )
        .map_err(|_| RdsPriceError::InvalidMonthlyConversion)?;
        let monthly_scaled = price_quantity(rate, month)
            .map_err(|_| RdsPriceError::InvalidMonthlyConversion)?
            .amount()
            .scaled_units();
        let micros = monthly_scaled
            .checked_div(10_000)
            .filter(|_| monthly_scaled % 10_000 == 0 && monthly_scaled > 0)
            .ok_or(RdsPriceError::InvalidMonthlyConversion)?;
        let selected_dimensions = offer
            .dimensions()
            .iter()
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect::<Vec<_>>();
        Ok(Self {
            rate_per_unit: Some(micros),
            authority: Some(RdsPriceAuthority {
                resource: resource.clone(),
                region: resource.region.as_str().to_owned(),
                sku: sku.to_owned(),
                dimensions: selected_dimensions,
                currency: Currency::USD.code(),
                unit: rate.unit(),
                rate_date: rate.rate_date(),
                index_date: index.source_date(),
                assessment_date: at.date(),
                index_sha256: *index.source_sha256(),
                monthly_usd_micros: micros,
            }),
        })
    }

    /// Missing price evidence; no scalar is available to make a savings claim.
    pub const fn unresolved() -> Self {
        Self {
            rate_per_unit: None,
            authority: None,
        }
    }

    pub fn applies_to(&self, resource: &ResourceKey) -> bool {
        let Some(authority) = self.authority.as_ref() else {
            return false;
        };
        Some(authority.monthly_usd_micros) == self.rate_per_unit
            && authority.resource == *resource
            && authority.region == resource.region.as_str()
            && authority.currency == *b"USD"
            && authority.unit == crate::prices::p01::Unit::Hours
            && authority.rate_date <= authority.index_date
            && authority.index_date <= authority.assessment_date
            && !authority.sku.is_empty()
            && authority
                .dimensions
                .iter()
                .any(|(key, value)| key == "instanceType" && !value.is_empty())
            && authority
                .dimensions
                .iter()
                .any(|(key, value)| key == "regionCode" && value == &authority.region)
            && authority.index_sha256.iter().any(|byte| *byte != 0)
    }

    /// Exact AWS Price List provenance carried by this rate, if resolved.
    pub fn authority(&self) -> Option<&RdsPriceAuthority> {
        self.authority.as_ref()
    }
}

impl RdsPriceAuthority {
    pub fn resource(&self) -> &ResourceKey {
        &self.resource
    }
    pub fn region(&self) -> &str {
        &self.region
    }
    pub fn sku(&self) -> &str {
        &self.sku
    }
    pub fn dimensions(&self) -> &[(String, String)] {
        &self.dimensions
    }
    pub const fn currency(&self) -> [u8; 3] {
        self.currency
    }
    pub const fn unit(&self) -> crate::prices::p01::Unit {
        self.unit
    }
    pub const fn rate_date(&self) -> crate::prices::p01::PriceDate {
        self.rate_date
    }
    pub const fn index_date(&self) -> crate::prices::p01::PriceDate {
        self.index_date
    }
    pub const fn assessment_date(&self) -> crate::prices::p01::PriceDate {
        self.assessment_date
    }
    pub const fn index_sha256(&self) -> &[u8; 32] {
        &self.index_sha256
    }
    pub const fn monthly_usd_micros(&self) -> i128 {
        self.monthly_usd_micros
    }
}
