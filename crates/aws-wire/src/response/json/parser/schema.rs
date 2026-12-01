use super::{DecodeError, Key, ResponseContext};
use inventory_core::{
    catalog::{Member, Shape, Target},
    record::{KeyRef, RecordBuilder},
};
use std::borrow::Cow;

pub(super) fn member_target<'a>(
    context: ResponseContext<'a>,
    target: Option<Target>,
    name: Cow<'a, str>,
) -> Result<(Option<Target>, Key<'a>), DecodeError> {
    let Some(target) = target else {
        return Ok((None, Key::Ignore));
    };
    match target {
        Target::Prelude("document") => Ok((Some(target), Key::Name(name, None))),
        Target::Shape(index) => {
            let shape = context
                .service
                .shape(index)?
                .ok_or(DecodeError::Invalid("missing shape"))?;
            let (target, key) = named_member(shape, name)?;
            if matches!(key, Key::Field(id, _, _) if context.limits.excluded_members.contains(id)) {
                return Ok((None, Key::Ignore));
            }
            Ok((target, key))
        }
        _ => Ok((None, Key::Ignore)),
    }
}

fn named_member<'a>(
    shape: Shape<'_>,
    name: Cow<'a, str>,
) -> Result<(Option<Target>, Key<'a>), DecodeError> {
    match shape.kind()? {
        "document" => Ok((Some(Target::Prelude("document")), Key::Name(name, None))),
        "map" => Ok((
            shape.map_value()?,
            Key::Name(name, shape.map_value_wire()?.timestamp_format()?),
        )),
        "structure" | "union" => find_member(shape, name.as_ref()),
        _ => Ok((None, Key::Ignore)),
    }
}

fn find_member<'a>(shape: Shape<'_>, name: &str) -> Result<(Option<Target>, Key<'a>), DecodeError> {
    for item in shape.members()? {
        let member = item?;
        if member
            .wire()?
            .json_name()?
            .map_or(member.name()?, |name| name)
            == name
        {
            return member_key(member);
        }
    }
    Ok((None, Key::Ignore))
}

fn member_key<'a>(member: Member<'_>) -> Result<(Option<Target>, Key<'a>), DecodeError> {
    let wire = member.wire()?;
    if !crate::response::defaults::is_document(wire.binding()?) {
        return Ok((None, Key::Ignore));
    }
    let defaulted = !wire.client_optional()?
        && (member.required
            || wire
                .default_value()?
                .is_some_and(|value| !matches!(value, inventory_core::record::ValueRef::Null)));
    Ok((
        Some(member.target),
        Key::Field(member.id, wire.timestamp_format()?, defaulted),
    ))
}

pub(super) fn object_target(
    context: ResponseContext<'_>,
    target: Option<Target>,
) -> Result<Option<Target>, DecodeError> {
    let Some(target) = target else {
        return Ok(None);
    };
    match target {
        Target::Prelude("document" | "unit") => Ok(Some(target)),
        Target::Shape(index) => {
            let shape = context
                .service
                .shape(index)?
                .ok_or(DecodeError::Invalid("missing shape"))?;
            match shape.kind()? {
                "structure" | "union" | "map" | "document" => Ok(Some(target)),
                _ => Err(DecodeError::Invalid("object for scalar shape")),
            }
        }
        _ => Err(DecodeError::Invalid("object for scalar shape")),
    }
}

pub(super) fn shape_kind(
    context: ResponseContext<'_>,
    target: Target,
) -> Result<&'static str, DecodeError> {
    match target {
        Target::Prelude(kind) => Ok(kind),
        Target::Shape(index) => Ok(context
            .service
            .shape(index)?
            .ok_or(DecodeError::Invalid("missing shape"))?
            .kind()?),
        _ => Err(DecodeError::Unsupported("non-exhaustive target")),
    }
}

pub(super) fn element_target(
    context: ResponseContext<'_>,
    target: Option<Target>,
) -> Result<Option<Target>, DecodeError> {
    match target {
        None => Ok(None),
        Some(Target::Prelude("document")) => Ok(Some(Target::Prelude("document"))),
        Some(Target::Shape(index)) => {
            let shape = context
                .service
                .shape(index)?
                .ok_or(DecodeError::Invalid("missing list shape"))?;
            match shape.kind()? {
                "list" => Ok(shape.element()?),
                "document" => Ok(Some(Target::Prelude("document"))),
                _ => Err(DecodeError::Invalid("array for non-list shape")),
            }
        }
        _ => Err(DecodeError::Invalid("array for non-list shape")),
    }
}

pub(super) fn preserves_null(
    context: ResponseContext<'_>,
    target: Option<Target>,
) -> Result<bool, DecodeError> {
    match target {
        Some(Target::Prelude("document")) => Ok(true),
        Some(Target::Shape(index)) => {
            let shape = context
                .service
                .shape(index)?
                .ok_or(DecodeError::Invalid("missing shape"))?;
            Ok(shape.kind()? == "document" || shape.wire()?.sparse()?)
        }
        _ => Ok(false),
    }
}

pub(super) fn nodes_add(
    nodes: &mut usize,
    context: ResponseContext<'_>,
) -> Result<(), DecodeError> {
    *nodes = nodes
        .checked_add(1)
        .ok_or(DecodeError::Limit("response nodes"))?;
    if *nodes > context.limits.nodes() {
        return Err(DecodeError::Limit("response nodes"));
    }
    Ok(())
}

pub(super) fn nested_depth(
    depth: usize,
    context: ResponseContext<'_>,
) -> Result<usize, DecodeError> {
    let next = depth
        .checked_add(1)
        .ok_or(DecodeError::Limit("response depth"))?;
    if next > context.limits.depth() {
        return Err(DecodeError::Limit("response depth"));
    }
    Ok(next)
}
pub(super) fn borrow_name<'a>(
    body: &'a [u8],
    start: usize,
    decoded: &str,
) -> Result<Cow<'a, str>, DecodeError> {
    let remaining = body.get(start..).ok_or(DecodeError::Invalid("JSON key"))?;
    let opening = remaining
        .iter()
        .position(|byte| *byte == b'"')
        .ok_or(DecodeError::Invalid("JSON key"))?;
    let content_start = start
        .checked_add(opening)
        .and_then(|index| index.checked_add(1))
        .ok_or(DecodeError::Invalid("JSON key"))?;
    let content = body
        .get(content_start..)
        .ok_or(DecodeError::Invalid("JSON key"))?;
    let mut escaped = false;
    let closing = content
        .iter()
        .position(|byte| {
            if escaped {
                escaped = false;
                false
            } else if *byte == b'\\' {
                escaped = true;
                false
            } else {
                *byte == b'"'
            }
        })
        .ok_or(DecodeError::Invalid("JSON key"))?;
    let raw = content
        .get(..closing)
        .ok_or(DecodeError::Invalid("JSON key"))?;
    if raw.contains(&b'\\') {
        let mut owned = String::new();
        owned.try_reserve_exact(decoded.len())?;
        owned.push_str(decoded);
        Ok(Cow::Owned(owned))
    } else {
        Ok(Cow::Borrowed(std::str::from_utf8(raw).map_err(syntax)?))
    }
}

pub(super) fn syntax<E>(_: E) -> DecodeError {
    DecodeError::Invalid("JSON syntax")
}

pub(super) fn begin_map(builder: &mut RecordBuilder, key: Key<'_>) -> Result<(), DecodeError> {
    match key {
        Key::Field(id, _, _) => builder.begin_map(Some(KeyRef::Field(id)))?,
        Key::Name(name, _) => builder.begin_map(Some(KeyRef::Name(name.as_ref())))?,
        Key::List(_) => builder.begin_map(None)?,
        Key::Ignore => return Err(DecodeError::Invalid("map without key")),
    }
    Ok(())
}

pub(super) fn begin_list(builder: &mut RecordBuilder, key: Key<'_>) -> Result<(), DecodeError> {
    match key {
        Key::Field(id, _, _) => builder.begin_list(Some(KeyRef::Field(id)))?,
        Key::Name(name, _) => builder.begin_list(Some(KeyRef::Name(name.as_ref())))?,
        Key::List(_) => builder.begin_list(None)?,
        Key::Ignore => return Err(DecodeError::Invalid("list without key")),
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::{borrow_name, syntax};
    use jiter::Jiter;
    use std::borrow::Cow;

    #[test]
    fn unescaped_name_borrows_input_bytes() -> Result<(), super::DecodeError> {
        let body = br#" {"plain-key":null}"#;
        let mut parser = Jiter::new(body);
        let start = parser.current_index();
        let decoded = parser
            .next_object()
            .map_err(syntax)?
            .ok_or(super::DecodeError::Invalid("missing JSON key"))?;
        let name = borrow_name(body, start, decoded)?;
        assert!(matches!(name, Cow::Borrowed(_)));
        assert_eq!(name, "plain-key");
        Ok(())
    }

    #[test]
    fn escaped_name_owns_decoded_bytes() -> Result<(), super::DecodeError> {
        let body = br#" {"escaped\u002dkey":null}"#;
        let mut parser = Jiter::new(body);
        let start = parser.current_index();
        let decoded = parser
            .next_object()
            .map_err(syntax)?
            .ok_or(super::DecodeError::Invalid("missing JSON key"))?;
        let name = borrow_name(body, start, decoded)?;
        assert!(matches!(name, Cow::Owned(_)));
        assert_eq!(name, "escaped-key");
        Ok(())
    }
}
