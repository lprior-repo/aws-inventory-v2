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
    instance_type_digest: [u8; 32],
    alternative_instance_type_digest: [u8; 32],
    currency: [u8; 3],
    unit: crate::prices::p01::Unit,
    rate_date: crate::prices::p01::PriceDate,
    index_date: crate::prices::p01::PriceDate,
    assessment_date: crate::prices::p01::PriceDate,
    index_sha256: [u8; 32],
    monthly_usd_micros: i128,
    alternative_monthly_usd_micros: Option<i128>,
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
    MissingAlternativeOffer,
}

#[derive(Clone, Copy)]
pub struct RdsOfferQuery<'a> {
    pub sku: &'a str,
    pub dimensions: &'a [(&'a str, &'a str)],
    pub dimension_code: &'a str,
}

impl RdsRates {
    pub fn from_price_index(
        index: &crate::prices::p02::PriceIndex,
        resource: &ResourceKey,
        current: RdsOfferQuery<'_>,
        alternative: RdsOfferQuery<'_>,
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
        let RdsOfferQuery {
            sku,
            dimensions,
            dimension_code,
        } = current;
        let RdsOfferQuery {
            sku: alternative_sku,
            dimensions: alternative_dimensions,
            dimension_code: alternative_dimension_code,
        } = alternative;
        if alternative_dimensions
            .iter()
            .find(|(key, _)| *key == "regionCode")
            .map(|(_, value)| *value)
            != Some(resource.region.as_str())
        {
            return Err(RdsPriceError::RegionMismatch);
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
                .skip(index)
                .skip(1)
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
        let current_instance_type = offer
            .dimensions()
            .iter()
            .find(|(key, _)| key == "instanceType")
            .map(|(_, value)| value.as_str())
            .ok_or(RdsPriceError::MissingInstanceType)?;
        let rate = resolved
            .rate()
            .as_rate()
            .ok_or(RdsPriceError::WrongCurrencyOrUnit)?;
        if rate.amount().currency() != Currency::USD || rate.unit() != Unit::Hours {
            return Err(RdsPriceError::WrongCurrencyOrUnit);
        }
        let month = UsageQuantity::new(
            Unit::Hours,
            DecimalScaled::from_scaled(720_i128 * 10_000_000_000),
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
        let alternative_resolved = resolve_rate(
            index,
            RateQuery {
                region: index.region(),
                sku: alternative_sku,
                dimensions: alternative_dimensions,
                term_type: "OnDemand",
                dimension_code: alternative_dimension_code,
                currency: Currency::USD,
                at,
                tier: 0,
            },
        )
        .map_err(|_| RdsPriceError::MissingAlternativeOffer)?;
        let alternative_offer = alternative_resolved.offer();
        let alternative_instance_type = alternative_offer
            .dimensions()
            .iter()
            .find(|(key, _)| key == "instanceType")
            .map(|(_, value)| value.as_str())
            .filter(|value| !value.is_empty() && *value != current_instance_type)
            .ok_or(RdsPriceError::MissingAlternativeOffer)?;
        let alternative_exact_dimensions = alternative_dimensions.len()
            == alternative_offer.dimensions().len()
            && alternative_dimensions.iter().all(|(key, value)| {
                alternative_offer
                    .dimensions()
                    .iter()
                    .any(|(selected_key, selected_value)| {
                        selected_key == key && selected_value == value
                    })
            });
        let alternative_rate = alternative_resolved
            .rate()
            .as_rate()
            .filter(|rate| {
                rate.amount().currency() == Currency::USD
                    && rate.unit() == Unit::Hours
                    && alternative_offer.product_family() == Some("Database Instance")
                    && alternative_exact_dimensions
            })
            .ok_or(RdsPriceError::MissingAlternativeOffer)?;
        let alternative_monthly = price_quantity(alternative_rate, month)
            .map_err(|_| RdsPriceError::InvalidMonthlyConversion)?
            .amount()
            .scaled_units();
        let alternative_micros = alternative_monthly
            .checked_div(10_000)
            .filter(|_| alternative_monthly % 10_000 == 0 && alternative_monthly > 0)
            .ok_or(RdsPriceError::InvalidMonthlyConversion)?;
        if alternative_micros >= micros {
            return Err(RdsPriceError::MissingAlternativeOffer);
        }
        let selected_dimensions = offer
            .dimensions()
            .iter()
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect::<Vec<_>>();
        Ok(Self {
            rate_per_unit: Some(micros),
            alternative_rate_per_unit: Some(alternative_micros),
            authority: Some(RdsPriceAuthority {
                resource: resource.clone(),
                region: resource.region.as_str().to_owned(),
                sku: sku.to_owned(),
                dimensions: selected_dimensions,
                instance_type_digest: *blake3::hash(current_instance_type.as_bytes()).as_bytes(),
                alternative_instance_type_digest: *blake3::hash(
                    alternative_instance_type.as_bytes(),
                )
                .as_bytes(),
                currency: Currency::USD.code(),
                unit: rate.unit(),
                rate_date: rate.rate_date(),
                index_date: index.source_date(),
                assessment_date: at.date(),
                index_sha256: *index.source_sha256(),
                monthly_usd_micros: micros,
                alternative_monthly_usd_micros: Some(alternative_micros),
            }),
        })
    }

    pub const fn unresolved() -> Self {
        Self {
            rate_per_unit: None,
            alternative_rate_per_unit: None,
            authority: None,
        }
    }

    pub fn applies_to_instance_class(
        &self,
        resource: &ResourceKey,
        instance_type_digest: &[u8; 32],
        alternative_instance_type_digest: Option<[u8; 32]>,
    ) -> bool {
        self.applies_to(resource)
            && self.authority.as_ref().is_some_and(|authority| {
                authority.instance_type_digest == *instance_type_digest
                    && alternative_instance_type_digest
                        == Some(authority.alternative_instance_type_digest)
            })
    }

    pub fn applies_to(&self, resource: &ResourceKey) -> bool {
        let Some(authority) = self.authority.as_ref() else {
            return false;
        };
        Some(authority.monthly_usd_micros) == self.rate_per_unit
            && authority.alternative_monthly_usd_micros == self.alternative_rate_per_unit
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

    pub const fn alternative_monthly_usd_micros(&self) -> Option<i128> {
        self.alternative_monthly_usd_micros
    }
}
