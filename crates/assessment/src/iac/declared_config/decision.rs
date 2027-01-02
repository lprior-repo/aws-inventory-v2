#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(state: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnknownReason {
    #[cfg_attr(flux, flux::variant(UnknownReason[3]))]
    UnsupportedExpression,
    #[cfg_attr(flux, flux::variant(UnknownReason[5]))]
    NestingLimitExceeded,
    #[cfg_attr(flux, flux::variant(UnknownReason[6]))]
    ValueLimitExceeded,
    #[cfg_attr(flux, flux::variant(UnknownReason[7]))]
    InvalidDeclaration,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(state: int))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConfiguredValue<V> {
    #[cfg_attr(flux, flux::variant(ConfiguredValue<V>[0]))]
    Absent,
    #[cfg_attr(flux, flux::variant(ConfiguredValue<V>[1]))]
    ExplicitNull,
    #[cfg_attr(flux, flux::variant((V) -> ConfiguredValue<V>[2]))]
    Known(V),
    #[cfg_attr(flux, flux::variant((UnknownReason[@state]) -> ConfiguredValue<V>[state]))]
    Unknown(UnknownReason),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(state: int))]
pub(crate) enum ScalarUnknownKind<V> {
    #[cfg_attr(flux, flux::variant(ScalarUnknownKind<V>[1]))]
    Null,
    #[cfg_attr(flux, flux::variant((V) -> ScalarUnknownKind<V>[2]))]
    Scalar(V),
    #[cfg_attr(flux, flux::variant(ScalarUnknownKind<V>[3]))]
    UnsupportedExpression,
    #[cfg_attr(flux, flux::variant((UnknownReason[@state]) -> ScalarUnknownKind<V>[state]))]
    Unknown(UnknownReason),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(state: int))]
#[derive(Clone, PartialEq)]
pub(crate) enum RawValueKind<V, A, O, S> {
    #[cfg_attr(flux, flux::variant(RawValueKind<V, A, O, S>[1]))]
    Null,
    #[cfg_attr(flux, flux::variant((V) -> RawValueKind<V, A, O, S>[2]))]
    Scalar(V),
    #[cfg_attr(flux, flux::variant((A) -> RawValueKind<V, A, O, S>[4]))]
    Array(A),
    #[cfg_attr(flux, flux::variant((O) -> RawValueKind<V, A, O, S>[4]))]
    Object(O),
    #[cfg_attr(flux, flux::variant((S) -> RawValueKind<V, A, O, S>[4]))]
    Sensitive(S),
    #[cfg_attr(flux, flux::variant(RawValueKind<V, A, O, S>[3]))]
    UnsupportedExpression,
    #[cfg_attr(flux, flux::variant((UnknownReason[@state]) -> RawValueKind<V, A, O, S>[state]))]
    UnresolvedExpression(UnknownReason),
    #[cfg_attr(flux, flux::variant((UnknownReason[@state]) -> RawValueKind<V, A, O, S>[state]))]
    Invalid(UnknownReason),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(state: int))]
pub(crate) enum ValueDispatch<V, A, O, S> {
    #[cfg_attr(flux, flux::variant((ConfiguredValue<V>[@state]) -> ValueDispatch<V, A, O, S>[state]))]
    Ready(ConfiguredValue<V>),
    #[cfg_attr(flux, flux::variant((A) -> ValueDispatch<V, A, O, S>[4]))]
    Array(A),
    #[cfg_attr(flux, flux::variant((O) -> ValueDispatch<V, A, O, S>[4]))]
    Object(O),
    #[cfg_attr(flux, flux::variant((S) -> ValueDispatch<V, A, O, S>[4]))]
    Sensitive(S),
}

#[inline]
#[cfg_attr(flux, flux::sig(fn(ScalarUnknownKind<V>[@state]) -> ConfiguredValue<V>[state]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match raw {
        ScalarUnknownKind::Null => result == ConfiguredValue::ExplicitNull,
        ScalarUnknownKind::Scalar(value) => result == ConfiguredValue::Known(value),
        ScalarUnknownKind::UnsupportedExpression => result == ConfiguredValue::Unknown(
            UnknownReason::UnsupportedExpression,
        ),
        ScalarUnknownKind::Unknown(reason) => result == ConfiguredValue::Unknown(reason),
    },
))]
pub(crate) fn dispatch_scalar_or_unknown<V>(raw: ScalarUnknownKind<V>) -> ConfiguredValue<V> {
    match raw {
        ScalarUnknownKind::Null => ConfiguredValue::ExplicitNull,
        ScalarUnknownKind::Scalar(value) => ConfiguredValue::Known(value),
        ScalarUnknownKind::UnsupportedExpression => {
            ConfiguredValue::Unknown(UnknownReason::UnsupportedExpression)
        }
        ScalarUnknownKind::Unknown(reason) => ConfiguredValue::Unknown(reason),
    }
}

#[inline]
#[cfg_attr(flux, flux::sig(fn(RawValueKind<V, A, O, S>[@state]) -> ValueDispatch<V, A, O, S>[state]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match raw {
        RawValueKind::Null => result == ValueDispatch::Ready(ConfiguredValue::ExplicitNull),
        RawValueKind::Scalar(value) => result == ValueDispatch::Ready(ConfiguredValue::Known(value)),
        RawValueKind::Array(values) => result == ValueDispatch::Array(values),
        RawValueKind::Object(values) => result == ValueDispatch::Object(values),
        RawValueKind::Sensitive(value) => result == ValueDispatch::Sensitive(value),
        RawValueKind::UnsupportedExpression => result == ValueDispatch::Ready(
            ConfiguredValue::Unknown(UnknownReason::UnsupportedExpression),
        ),
        RawValueKind::UnresolvedExpression(reason) =>
            result == ValueDispatch::Ready(ConfiguredValue::Unknown(reason)),
        RawValueKind::Invalid(reason) =>
            result == ValueDispatch::Ready(ConfiguredValue::Unknown(reason)),
    },
))]
pub(crate) fn dispatch_value<V, A, O, S>(
    raw: RawValueKind<V, A, O, S>,
) -> ValueDispatch<V, A, O, S> {
    match raw {
        RawValueKind::Null => {
            ValueDispatch::Ready(dispatch_scalar_or_unknown(ScalarUnknownKind::Null))
        }
        RawValueKind::Scalar(value) => {
            ValueDispatch::Ready(dispatch_scalar_or_unknown(ScalarUnknownKind::Scalar(value)))
        }
        RawValueKind::Array(values) => ValueDispatch::Array(values),
        RawValueKind::Object(values) => ValueDispatch::Object(values),
        RawValueKind::Sensitive(value) => ValueDispatch::Sensitive(value),
        RawValueKind::UnsupportedExpression => ValueDispatch::Ready(dispatch_scalar_or_unknown(
            ScalarUnknownKind::UnsupportedExpression,
        )),
        RawValueKind::UnresolvedExpression(reason) => ValueDispatch::Ready(
            dispatch_scalar_or_unknown(ScalarUnknownKind::Unknown(reason)),
        ),
        RawValueKind::Invalid(reason) => ValueDispatch::Ready(dispatch_scalar_or_unknown(
            ScalarUnknownKind::Unknown(reason),
        )),
    }
}

#[cfg_attr(flux, flux::sig(fn(resource_type_nonempty: bool, property_valid: bool) -> bool[resource_type_nonempty && property_valid]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (resource_type_nonempty && property_valid),
))]
#[must_use]
pub fn declaration_is_valid(resource_type_nonempty: bool, property_valid: bool) -> bool {
    resource_type_nonempty && property_valid
}

#[cfg_attr(flux, flux::sig(fn(depth: usize, max_depth: usize) -> bool[depth >= max_depth]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (depth >= max_depth),
))]
#[must_use]
pub fn depth_exceeded(depth: usize, max_depth: usize) -> bool {
    depth >= max_depth
}

#[cfg_attr(flux, flux::sig(fn(payload_supported: bool, payload_is_null: bool) -> u8[if !payload_supported { 0 } else if payload_is_null { 2 } else { 1 }]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == if !payload_supported { 0u8 } else if payload_is_null { 2u8 } else { 1u8 },
))]
#[must_use]
pub fn sensitive_state(payload_supported: bool, payload_is_null: bool) -> u8 {
    if !payload_supported {
        0
    } else if payload_is_null {
        2
    } else {
        1
    }
}
