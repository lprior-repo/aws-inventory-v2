use super::number::valid_cty_number;
use super::{Map, Value};

const MAX_DEPTH: usize = 128;

#[cfg(test)]
thread_local! {
    static ATTRIBUTE_NAME_PROBES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

pub(super) fn valid_outputs(outputs: &Map<'_>) -> bool {
    outputs.values().all(valid_output)
}

fn valid_output(output: &Value) -> bool {
    let Some(fields) = output.as_object() else {
        return false;
    };
    let (Some(value), Some(descriptor)) = (fields.get("value"), fields.get("type")) else {
        return false;
    };
    let shape = fields
        .keys()
        .all(|key| matches!(key.as_ref(), "value" | "type" | "sensitive" | "deprecated"))
        && fields
            .get("sensitive")
            .is_none_or(|item_value| matches!(item_value, Value::Boolean))
        && fields
            .get("deprecated")
            .is_none_or(|item_value| matches!(item_value, Value::String(_)));
    shape && matches_descriptor(descriptor, value, MAX_DEPTH)
}

pub(super) fn matches_descriptor(descriptor: &Value<'_>, value: &Value<'_>, depth: usize) -> bool {
    let mut schema = Schema::default();
    schema
        .compile(descriptor, depth)
        .is_some_and(|ty| schema.matches(&ty, value, depth))
}

fn dynamic_parts<'a, 'data>(
    fields: &'a Map<'data>,
) -> Option<(&'a Value<'data>, &'a Value<'data>)> {
    if fields.len() != 2 {
        return None;
    }
    Some((fields.get("type")?, fields.get("value")?))
}

enum CtyType<'a> {
    String,
    Number,
    Bool,
    Dynamic,
    Sequence(SequenceKind, usize),
    Map(usize),
    Tuple(Vec<CtyType<'a>>),
    Object(ObjectType<'a>),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SequenceKind {
    List,
    Set,
}

struct Attribute<'a> {
    name: &'a str,
    ty: CtyType<'a>,
}

impl Attribute<'_> {
    fn name(&self) -> &str {
        #[cfg(test)]
        ATTRIBUTE_NAME_PROBES.with(|probes| probes.set(probes.get().saturating_add(1)));
        self.name
    }
}

struct ObjectType<'a> {
    attributes: Vec<Attribute<'a>>,
    optional: Vec<usize>,
}

impl ObjectType<'_> {
    fn attribute_index(&self, name: &str) -> Option<usize> {
        self.attributes
            .binary_search_by(|attribute| attribute.name().cmp(name))
            .ok()
    }

    fn is_optional(&self, index: usize) -> bool {
        self.optional.binary_search(&index).is_ok()
    }

    fn attribute_type(&self, name: &str) -> Option<&CtyType<'_>> {
        self.attributes
            .get(self.attribute_index(name)?)
            .map(|attribute| &attribute.ty)
    }

    fn matches(&self, schema: &Schema<'_>, items: &Map<'_>, depth: usize) -> bool {
        items.len() <= self.attributes.len()
            && items.iter().all(|(name, item)| {
                self.attribute_type(name)
                    .is_some_and(|ty| schema.matches(ty, item, depth))
            })
    }
}

#[derive(Default)]
struct Schema<'a> {
    elements: Vec<CtyType<'a>>,
}

fn accept_signature(resolved: &mut Vec<u8>, current: &mut Vec<u8>, found: &mut bool) -> bool {
    if *found {
        return resolved.as_slice() == current.as_slice();
    }
    std::mem::swap(resolved, current);
    *found = true;
    true
}

impl<'a> Schema<'a> {
    fn compile(&mut self, descriptor: &'a Value<'_>, depth: usize) -> Option<CtyType<'a>> {
        let next = depth.checked_sub(1)?;
        match descriptor {
            Value::String(name) => match name.as_ref() {
                "string" => Some(CtyType::String),
                "number" => Some(CtyType::Number),
                "bool" => Some(CtyType::Bool),
                "dynamic" => Some(CtyType::Dynamic),
                _ => None,
            },
            Value::Array(parts) => self.compile_composite(parts, next),
            Value::Null | Value::Boolean | Value::Number(_) | Value::Object(_) => None,
        }
    }

    fn compile_composite(&mut self, parts: &'a [Value<'_>], depth: usize) -> Option<CtyType<'a>> {
        match parts {
            [Value::String(kind), element] if kind == "list" => self
                .compile_element(element, depth)
                .map(|index| CtyType::Sequence(SequenceKind::List, index)),
            [Value::String(kind), element] if kind == "set" => self
                .compile_element(element, depth)
                .map(|index| CtyType::Sequence(SequenceKind::Set, index)),
            [Value::String(kind), element] if kind == "map" => {
                self.compile_element(element, depth).map(CtyType::Map)
            }
            [Value::String(kind), Value::Array(types)] if kind == "tuple" => {
                self.compile_tuple(types, depth)
            }
            [Value::String(kind), Value::Object(types)] if kind == "object" => {
                self.compile_object(types, &[], depth).map(CtyType::Object)
            }
            [
                Value::String(kind),
                Value::Object(types),
                Value::Array(optional),
            ] if kind == "object" => self
                .compile_object(types, optional, depth)
                .map(CtyType::Object),
            _ => None,
        }
    }

    fn compile_tuple(&mut self, types: &'a [Value<'_>], depth: usize) -> Option<CtyType<'a>> {
        let mut compiled = Vec::new();
        if compiled.try_reserve_exact(types.len()).is_err() {
            return None;
        }
        for ty in types {
            compiled.push(self.compile(ty, depth)?);
        }
        Some(CtyType::Tuple(compiled))
    }

    fn compile_element(&mut self, element: &'a Value<'_>, depth: usize) -> Option<usize> {
        let ty = self.compile(element, depth)?;
        self.elements.try_reserve(1).ok()?;
        let index = self.elements.len();
        self.elements.push(ty);
        Some(index)
    }

    fn compile_object(
        &mut self,
        types: &'a Map<'_>,
        optional: &[Value<'_>],
        depth: usize,
    ) -> Option<ObjectType<'a>> {
        let mut object = ObjectType {
            attributes: self.compile_object_attributes(types, depth)?,
            optional: Vec::new(),
        };
        object.optional = self.collect_optional_indices(&object, optional)?;
        Some(object)
    }

    fn compile_object_attributes(
        &mut self,
        types: &'a Map<'_>,
        depth: usize,
    ) -> Option<Vec<Attribute<'a>>> {
        let mut attributes = Vec::new();
        attributes.try_reserve_exact(types.len()).ok()?;
        for (name, descriptor) in types {
            attributes.push(Attribute {
                name: name.as_ref(),
                ty: self.compile(descriptor, depth)?,
            });
        }
        Some(attributes)
    }

    fn collect_optional_indices(
        &self,
        object: &ObjectType<'a>,
        optional: &[Value<'_>],
    ) -> Option<Vec<usize>> {
        let mut optional_attributes = Vec::new();
        optional_attributes.try_reserve_exact(optional.len()).ok()?;
        for name in optional {
            let index = object.attribute_index(name.as_str()?)?;
            optional_attributes.push(index);
        }
        optional_attributes.sort_unstable();
        optional_attributes.dedup();
        Some(optional_attributes)
    }

    fn matches(&self, ty: &CtyType<'_>, value: &Value<'_>, depth: usize) -> bool {
        let Some(next) = depth.checked_sub(1) else {
            return false;
        };
        match (ty, value) {
            (_, Value::Null)
            | (CtyType::String, Value::String(_) | Value::Number(_) | Value::Boolean)
            | (CtyType::Bool, Value::Boolean) => true,
            (CtyType::Bool, Value::String(token)) => {
                matches!(token.as_ref(), "true" | "false" | "1" | "0")
            }
            (CtyType::Number, Value::Number(token) | Value::String(token)) => {
                valid_cty_number(token)
            }
            (CtyType::Dynamic, Value::Object(fields)) => dynamic_parts(fields)
                .is_some_and(|(descriptor, item)| matches_descriptor(descriptor, item, next)),
            (CtyType::Object(object), Value::Object(items)) => object.matches(self, items, next),
            (CtyType::Sequence(_, index), Value::Array(items)) => {
                self.matches_elements(*index, items, next)
            }
            (CtyType::Map(index), Value::Object(items)) => {
                self.matches_elements(*index, items.values(), next)
            }
            (CtyType::Tuple(types), Value::Array(items)) => {
                self.matches_tuple(types, items, next)
            }
            _ => false,
        }
    }

    fn matches_tuple(
        &self,
        types: &[CtyType<'_>],
        items: &[Value<'_>],
        depth: usize,
    ) -> bool {
        types.len() == items.len()
            && types
                .iter()
                .zip(items)
                .all(|(item_ty, item)| self.matches(item_ty, item, depth))
    }

    fn matches_elements<'value, 'data: 'value>(
        &self,
        index: usize,
        items: impl IntoIterator<Item = &'value Value<'data>>,
        depth: usize,
    ) -> bool {
        let Some(ty) = self.elements.get(index) else {
            return false;
        };
        matches_typed_elements(self, ty, items, depth)
    }
}

fn matches_typed_elements<'value, 'data: 'value>(
    schema: &Schema<'_>,
    ty: &CtyType<'_>,
    items: impl IntoIterator<Item = &'value Value<'data>>,
    depth: usize,
) -> bool {
    let check_resolved_type = contains_dynamic(schema, ty);
    let mut resolved = Vec::new();
    let mut current = Vec::new();
    let mut found = false;
    for item in items {
        if !schema.matches(ty, item, depth) {
            return false;
        }
        if !check_resolved_type || matches!(item, Value::Null) {
            continue;
        }
        current.clear();
        if !append_type_signature(schema, ty, item, depth, &mut current)
            || !accept_signature(&mut resolved, &mut current, &mut found)
        {
            return false;
        }
    }
    true
}

fn contains_dynamic(schema: &Schema<'_>, ty: &CtyType<'_>) -> bool {
    match ty {
        CtyType::Dynamic => true,
        CtyType::Sequence(_, index) | CtyType::Map(index) => schema
            .elements
            .get(*index)
            .is_some_and(|element| contains_dynamic(schema, element)),
        CtyType::Tuple(types) => types
            .iter()
            .any(|matched_ty| contains_dynamic(schema, matched_ty)),
        CtyType::Object(object) => object
            .attributes
            .iter()
            .any(|attribute| contains_dynamic(schema, &attribute.ty)),
        CtyType::String | CtyType::Number | CtyType::Bool => false,
    }
}

fn append_dynamic_signature(value: &Value<'_>, next: usize, signature: &mut Vec<u8>) -> bool {
    if matches!(value, Value::Null) {
        return push_signature_byte(signature, b'd');
    }
    let Some((descriptor, present_value)) = value.as_object().and_then(dynamic_parts) else {
        return false;
    };
    let mut resolved_schema = Schema::default();
    let Some(resolved_ty) = resolved_schema.compile(descriptor, next) else {
        return false;
    };
    append_type_signature(
        &resolved_schema,
        &resolved_ty,
        present_value,
        next,
        signature,
    )
}

fn append_object_signature(
    schema: &Schema<'_>,
    object: &ObjectType<'_>,
    value: &Value<'_>,
    next: usize,
    signature: &mut Vec<u8>,
) -> bool {
    let Some(items) = value.as_object() else {
        return false;
    };
    if !push_signature_byte(signature, b'o')
        || !push_signature_len(signature, object.attributes.len())
    {
        return false;
    }
    let null = Value::Null;
    object
        .attributes
        .iter()
        .enumerate()
        .all(|(index, attribute)| {
            let item = match items.get(attribute.name) {
                Some(value_item) => value_item,
                None => &null,
            };
            push_signature_bytes(signature, attribute.name.as_bytes())
                && push_signature_byte(signature, u8::from(object.is_optional(index)))
                && append_type_signature(schema, &attribute.ty, item, next, signature)
        })
}

fn append_type_signature(
    schema: &Schema<'_>,
    ty: &CtyType<'_>,
    value: &Value<'_>,
    depth: usize,
    signature: &mut Vec<u8>,
) -> bool {
    let Some(next) = depth.checked_sub(1) else {
        return false;
    };
    if matches!(ty, CtyType::Dynamic) {
        return append_dynamic_signature(value, next, signature);
    }
    if matches!(value, Value::Null) {
        return append_declared_type(schema, ty, depth, signature);
    }
    match ty {
        CtyType::String => push_signature_byte(signature, b's'),
        CtyType::Number => push_signature_byte(signature, b'n'),
        CtyType::Bool => push_signature_byte(signature, b'b'),
        CtyType::Dynamic => false,
        CtyType::Sequence(kind, index) => {
            let (Some(element), Some(items)) = (schema.elements.get(*index), value.as_array())
            else {
                return false;
            };
            let marker = if *kind == SequenceKind::List {
                b'l'
            } else {
                b'e'
            };
            push_signature_byte(signature, marker)
                && append_element_signature(schema, element, items.iter(), next, signature)
        }
        CtyType::Map(index) => append_map_signature(schema, *index, value, next, signature),
        CtyType::Tuple(types) => append_tuple_signature(schema, types, value, next, signature),
        CtyType::Object(object) => append_object_signature(schema, object, value, next, signature),
    }
}

fn append_map_signature(
    schema: &Schema<'_>,
    index: usize,
    value: &Value<'_>,
    depth: usize,
    signature: &mut Vec<u8>,
) -> bool {
    let Some(element) = schema.elements.get(index) else {
        return false;
    };
    let Some(items) = value.as_object() else {
        return false;
    };
    push_signature_byte(signature, b'm')
        && append_element_signature(schema, element, items.values(), depth, signature)
}

fn append_tuple_signature(
    schema: &Schema<'_>,
    types: &[CtyType<'_>],
    value: &Value<'_>,
    depth: usize,
    signature: &mut Vec<u8>,
) -> bool {
    let Some(items) = value.as_array() else {
        return false;
    };
    if types.len() != items.len()
        || !push_signature_byte(signature, b't')
        || !push_signature_len(signature, types.len())
    {
        return false;
    }
    types
        .iter()
        .zip(items)
        .all(|(item_ty, item)| append_type_signature(schema, item_ty, item, depth, signature))
}

fn append_declared_type(
    schema: &Schema<'_>,
    ty: &CtyType<'_>,
    depth: usize,
    signature: &mut Vec<u8>,
) -> bool {
    let Some(next) = depth.checked_sub(1) else {
        return false;
    };
    match ty {
        CtyType::String => push_signature_byte(signature, b's'),
        CtyType::Number => push_signature_byte(signature, b'n'),
        CtyType::Bool => push_signature_byte(signature, b'b'),
        CtyType::Dynamic => push_signature_byte(signature, b'd'),
        CtyType::Sequence(kind, index) => {
            let Some(element) = schema.elements.get(*index) else {
                return false;
            };
            push_signature_byte(
                signature,
                if *kind == SequenceKind::List {
                    b'l'
                } else {
                    b'e'
                },
            ) && append_declared_type(schema, element, next, signature)
        }
        CtyType::Map(index) => {
            let Some(element) = schema.elements.get(*index) else {
                return false;
            };
            push_signature_byte(signature, b'm')
                && append_declared_type(schema, element, next, signature)
        }
        CtyType::Tuple(types) => {
            push_signature_byte(signature, b't')
                && push_signature_len(signature, types.len())
                && types
                    .iter()
                    .all(|item_ty| append_declared_type(schema, item_ty, next, signature))
        }
        CtyType::Object(object) => {
            push_signature_byte(signature, b'o')
                && push_signature_len(signature, object.attributes.len())
                && object
                    .attributes
                    .iter()
                    .enumerate()
                    .all(|(index, attribute)| {
                        push_signature_bytes(signature, attribute.name.as_bytes())
                            && push_signature_byte(signature, u8::from(object.is_optional(index)))
                            && append_declared_type(schema, &attribute.ty, next, signature)
                    })
        }
    }
}

fn append_element_signature<'value, 'data: 'value>(
    schema: &Schema<'_>,
    element: &CtyType<'_>,
    items: impl Iterator<Item = &'value Value<'data>>,
    depth: usize,
    signature: &mut Vec<u8>,
) -> bool {
    if !contains_dynamic(schema, element) {
        return append_declared_type(schema, element, depth, signature);
    }
    let mut resolved = Vec::new();
    let mut current = Vec::new();
    let mut found = false;
    for item in items {
        if matches!(item, Value::Null) {
            continue;
        }
        current.clear();
        if !append_type_signature(schema, element, item, depth, &mut current) {
            return false;
        }
        if !accept_signature(&mut resolved, &mut current, &mut found) {
            return false;
        }
    }
    if found {
        append_signature_bytes(signature, &resolved)
    } else {
        append_declared_type(schema, element, depth, signature)
    }
}

fn push_signature_byte(signature: &mut Vec<u8>, byte: u8) -> bool {
    if signature.try_reserve(1).is_err() {
        return false;
    }
    signature.push(byte);
    true
}

fn push_signature_len(signature: &mut Vec<u8>, length: usize) -> bool {
    push_signature_bytes(signature, &length.to_le_bytes())
}

fn push_signature_bytes(signature: &mut Vec<u8>, bytes: &[u8]) -> bool {
    if !push_signature_len_raw(signature, bytes.len())
        || signature.try_reserve(bytes.len()).is_err()
    {
        return false;
    }
    signature.extend_from_slice(bytes);
    true
}

fn push_signature_len_raw(signature: &mut Vec<u8>, length: usize) -> bool {
    if signature.try_reserve(std::mem::size_of::<usize>()).is_err() {
        return false;
    }
    signature.extend_from_slice(&length.to_le_bytes());
    true
}

fn append_signature_bytes(signature: &mut Vec<u8>, bytes: &[u8]) -> bool {
    if signature.try_reserve(bytes.len()).is_err() {
        return false;
    }
    signature.extend_from_slice(bytes);
    true
}

#[cfg(test)]
mod tests {
    use super::super::parse_tf_state;
    use super::{ATTRIBUTE_NAME_PROBES, valid_cty_number, valid_output};
    use crate::iac::terraform_coverage::preflight::inspect;
    use std::cell::Cell;
    use std::fmt::{self, Write as _};

    #[test]
    fn object_outputs_treat_omitted_attributes_as_typed_nulls() {
        let cases: &[(&[u8], bool)] = &[
            (br#"{"type":["object",{"flag":"bool"}],"value":{}}"#, true),
            (
                br#"{"type":["object",{"flag":"bool","name":"string"},["name","name"]],"value":{"flag":null}}"#,
                true,
            ),
            (
                br#"{"type":["object",{"flag":"bool","name":"string"},["name"]],"value":{"name":"present"}}"#,
                true,
            ),
            (
                br#"{"type":["object",{"flag":"bool","name":"string"}],"value":{"extra":null}}"#,
                false,
            ),
            (
                br#"{"type":"dynamic","value":{"type":["object",{"flag":"bool"}],"value":{}}}"#,
                true,
            ),
            (
                br#"{"type":"dynamic","value":{"type":["object",{"flag":"bool"}],"value":{"flag":"true"}}}"#,
                true,
            ),
            (
                br#"{"type":["list",["object",{"name":"string"},["undeclared"]]],"value":[]}"#,
                false,
            ),
            (
                br#"{"type":["object",{"omitted":"unsupported"}],"value":{}}"#,
                false,
            ),
            (br#"{"type":"dynamic","value":{"type":"bool"}}"#, false),
            (br#"{"type":"dynamic","value":{"value":true}}"#, false),
            (br#"{"type":"dynamic","value":{"type":"bool","value":3}}"#, false),
            (br#"{"type":"dynamic","value":{"type":"bool","value":true,"x":null}}"#, false),
            (br#"{"type":["tuple",["bool"]],"value":[]}"#, false),
        ];
        for &(bytes, accepted) in cases {
            let output = inspect(bytes).ok();
            assert_eq!(output.as_ref().map(valid_output), Some(accepted));
        }
    }

    #[test]
    fn dynamic_collection_elements_require_a_homogeneous_resolved_type() {
        let cases: &[(&[u8], bool)] = &[
            (
                br#"{"type":["list","dynamic"],"value":[{"type":"string","value":"x"},{"type":"string","value":"y"}]}"#,
                true,
            ),
            (
                br#"{"type":["list","dynamic"],"value":[{"type":"string","value":"x"},{"type":"bool","value":true}]}"#,
                false,
            ),
            (
                br#"{"type":["list","dynamic"],"value":[{"type":"string","value":null},{"type":"bool","value":true}]}"#,
                false,
            ),
            (
                br#"{"type":["list","dynamic"],"value":[{"type":"string","value":null},{"type":"string","value":"x"}]}"#,
                true,
            ),
            (
                br#"{"type":["list","dynamic"],"value":[{"type":"number","value":null},{"type":"string","value":null}]}"#,
                false,
            ),
            (
                br#"{"type":["list","dynamic"],"value":[{"type":"number","value":null},{"type":"number","value":1}]}"#,
                true,
            ),
            (
                br#"{"type":["map","dynamic"],"value":{"first":{"type":"number","value":1},"second":{"type":"number","value":"2"}}}"#,
                true,
            ),
            (
                br#"{"type":["map","dynamic"],"value":{"first":{"type":"number","value":1},"second":{"type":"string","value":"2"}}}"#,
                false,
            ),
            (
                br#"{"type":["map","dynamic"],"value":{"first":{"type":"number","value":null},"second":{"type":"string","value":null}}}"#,
                false,
            ),
            (
                br#"{"type":["map","dynamic"],"value":{"first":{"type":"number","value":null},"second":{"type":"number","value":2}}}"#,
                true,
            ),
            (
                br#"{"type":["set","dynamic"],"value":[{"type":"bool","value":true},{"type":"string","value":"x"}]}"#,
                false,
            ),
            (
                br#"{"type":["set","dynamic"],"value":[{"type":"bool","value":true},{"type":"bool","value":false}]}"#,
                true,
            ),
            (
                br#"{"type":["set","dynamic"],"value":[{"type":"number","value":null},{"type":"bool","value":true}]}"#,
                false,
            ),
            (
                br#"{"type":["set","dynamic"],"value":[{"type":"number","value":null},{"type":"number","value":1}]}"#,
                true,
            ),
            (
                br#"{"type":["list","dynamic"],"value":[{"type":["object",{"name":"string"}],"value":{"name":"x"}},{"type":["object",{"name":"bool"}],"value":{"name":true}}]}"#,
                false,
            ),
            (
                br#"{"type":["list","dynamic"],"value":[{"type":["object",{"name":"string"}],"value":{"name":"x"}},{"type":["object",{"name":"string"}],"value":{"name":"y"}}]}"#,
                true,
            ),
            (
                br#"{"type":["list","dynamic"],"value":[{"type":["object",{"name":"string"},["name"]],"value":{}},{"type":["object",{"name":"string"}],"value":{"name":"x"}}]}"#,
                false,
            ),
            (
                br#"{"type":["list","dynamic"],"value":[{"type":["list","dynamic"],"value":[{"type":"string","value":"x"}]},{"type":["list","dynamic"],"value":[{"type":"string","value":"y"}]}]}"#,
                true,
            ),
            (
                br#"{"type":["list","dynamic"],"value":[{"type":["list","dynamic"],"value":[{"type":"string","value":"x"}]},{"type":["list","dynamic"],"value":[{"type":"bool","value":true}]}]}"#,
                false,
            ),
            (
                br#"{"type":["list","dynamic"],"value":[{"type":["set","dynamic"],"value":[{"type":"string","value":"x"}]},{"type":["set","dynamic"],"value":[{"type":"string","value":"y"}]}]}"#,
                true,
            ),
            (
                br#"{"type":["list","dynamic"],"value":[{"type":["set","dynamic"],"value":[{"type":"string","value":"x"}]},{"type":["set","dynamic"],"value":[{"type":"bool","value":true}]}]}"#,
                false,
            ),
            (
                br#"{"type":["list","dynamic"],"value":[{"type":["map","dynamic"],"value":{"a":{"type":"string","value":"x"}}},{"type":["map","dynamic"],"value":{"b":{"type":"string","value":"y"}}}]}"#,
                true,
            ),
            (
                br#"{"type":["list","dynamic"],"value":[{"type":["map","dynamic"],"value":{"a":{"type":"string","value":"x"}}},{"type":["map","dynamic"],"value":{"a":{"type":"bool","value":true}}}]}"#,
                false,
            ),
            (
                br#"{"type":["list","dynamic"],"value":[{"type":["object",{"item":"dynamic"}],"value":{"item":{"type":"string","value":"x"}}},{"type":["object",{"item":"dynamic"}],"value":{"item":{"type":"bool","value":true}}}]}"#,
                false,
            ),
            (
                br#"{"type":["list","dynamic"],"value":[{"type":["object",{"item":"dynamic"}],"value":{"item":{"type":"string","value":null}}},{"type":["object",{"item":"dynamic"}],"value":{"item":{"type":"string","value":"x"}}}]}"#,
                true,
            ),
            (
                br#"{"type":["list","dynamic"],"value":[{"type":["object",{"item":"dynamic"}],"value":{"item":{"type":"number","value":null}}},{"type":["object",{"item":"dynamic"}],"value":{"item":{"type":"string","value":null}}}]}"#,
                false,
            ),
            (
                br#"{"type":["list","dynamic"],"value":[{"type":["object",{"item":"dynamic"}],"value":{"item":{"type":"number","value":null}}},{"type":["object",{"item":"dynamic"}],"value":{"item":{"type":"number","value":null}}}]}"#,
                true,
            ),
            (
                br#"{"type":["list","dynamic"],"value":[{"type":["tuple",["dynamic","dynamic"]],"value":[{"type":"string","value":"x"},{"type":"bool","value":true}]},{"type":["tuple",["dynamic","dynamic"]],"value":[{"type":"string","value":"y"},{"type":"bool","value":false}]}]}"#,
                true,
            ),
            (
                br#"{"type":["list","dynamic"],"value":[{"type":["tuple",["dynamic","dynamic"]],"value":[{"type":"string","value":"x"},{"type":"bool","value":true}]},{"type":["tuple",["dynamic","dynamic"]],"value":[{"type":"bool","value":false},{"type":"string","value":"y"}]}]}"#,
                false,
            ),
            (
                br#"{"type":["list","dynamic"],"value":[{"type":["tuple",["string","bool"]],"value":["x",true]},{"type":["tuple",["string","bool"]],"value":["y",false]}]}"#,
                true,
            ),
            (
                br#"{"type":["list","dynamic"],"value":[{"type":["tuple",["string","bool"]],"value":["x",true]},{"type":["tuple",["string"]],"value":["y"]}]}"#,
                false,
            ),
            (
                br#"{"type":["list","dynamic"],"value":[{"type":["tuple",["dynamic","dynamic"]],"value":[{"type":"number","value":null},{"type":"string","value":"x"}]},{"type":["tuple",["dynamic","dynamic"]],"value":[{"type":"number","value":1},{"type":"string","value":"y"}]}]}"#,
                true,
            ),
            (
                br#"{"type":["list","dynamic"],"value":[{"type":["tuple",["dynamic","dynamic"]],"value":[{"type":"number","value":null},{"type":"string","value":"x"}]},{"type":["tuple",["dynamic","dynamic"]],"value":[{"type":"string","value":"1"},{"type":"string","value":"y"}]}]}"#,
                false,
            ),
            (
                br#"{"type":["object",{"items":["list","dynamic"]}],"value":{"items":[{"type":"number","value":1},{"type":"string","value":"x"}]}}"#,
                false,
            ),
        ];
        for &(bytes, accepted) in cases {
            let output = inspect(bytes).ok();
            assert_eq!(
                output.as_ref().map(valid_output),
                Some(accepted),
                "{bytes:?}"
            );
        }
    }

    #[test]
    fn primitive_outputs_accept_cty_coercions_but_not_composites() {
        let cases: &[(&[u8], bool)] = &[
            (br#"{"type":"string","value":true}"#, true),
            (br#"{"type":"string","value":false}"#, true),
            (br#"{"type":"string","value":1e646456993}"#, true),
            (br#"{"type":"string","value":{}}"#, false),
            (br#"{"type":"string","value":[]}"#, false),
            (br#"{"type":"bool","value":"false"}"#, true),
            (br#"{"type":"bool","value":"0"}"#, true),
            (br#"{"type":"bool","value":"1"}"#, true),
            (br#"{"type":"bool","value":"TRUE"}"#, false),
            (br#"{"type":"bool","value":1}"#, false),
            (br#"{"type":"number","value":"+.1e+401"}"#, true),
            (br#"{"type":"number","value":"01."}"#, true),
            (br#"{"type":"number","value":"9e646456992"}"#, false),
            (br#"{"type":"number","value":"1e"}"#, false),
            (br#"{"type":"number","value":""}"#, false),
            (br#"{"type":"number","value":"-."}"#, false),
            (br#"{"type":"number","value":true}"#, false),
        ];
        for &(bytes, accepted) in cases {
            let output = inspect(bytes).ok();
            assert_eq!(
                output.as_ref().map(valid_output),
                Some(accepted),
                "{bytes:?}"
            );
        }
    }

    #[test]
    fn number_outputs_bound_decimal_order_for_signed_exponents() {
        for (token, accepted) in [
            ("1e+646456991", true),
            ("-1E-646456991", true),
            ("1e646456992", true),
            ("8.808065258419816e646456992", true),
            ("8.808065258419817e646456992", false),
            ("-9e646456992", false),
            ("88.08e646456991", true),
            ("0.881e646456993", false),
            ("1E-646456992", true),
            ("2.83e-646456994", false),
            ("2.84e-646456994", true),
            ("0e1000000000", true),
            ("0.1e+646456992", true),
            ("10E-646456992", true),
        ] {
            assert_eq!(valid_cty_number(token), accepted, "{token}");
        }
    }

    const WIDTH: usize = 256;

    fn wide_sparse_state() -> Result<String, fmt::Error> {
        let mut state = String::from(
            r#"{"version":4,"serial":17,"lineage":"wide-output","resources":[],"outputs":{"records":{"type":["list",["object",{"#,
        );
        for index in 0..WIDTH {
            let separator = if index == 0 { "" } else { "," };
            write!(state, r#"{separator}"field{index}":"string""#)?;
        }
        state.push_str(r#"}]],"value":["#);
        for index in 0..WIDTH {
            let separator = if index == 0 { "" } else { "," };
            write!(state, r#"{separator}{{"field{index}":"present"}}"#)?;
        }
        state.push_str("]}}}");
        Ok(state)
    }

    #[test]
    fn wide_sparse_object_matching_has_bounded_name_probes() {
        const MAX_PROBES: usize = WIDTH * 10;
        assert!(wide_sparse_state().is_ok_and(|state| {
            ATTRIBUTE_NAME_PROBES.with(|probes| probes.set(0));
            matches!(
                parse_tf_state(state.as_bytes()),
                Ok(parsed) if parsed.serial == 17 && parsed.lineage == "wide-output"
            )
        }));
        let probes = ATTRIBUTE_NAME_PROBES.with(Cell::get);
        assert!((WIDTH..=MAX_PROBES).contains(&probes), "{probes} probes");
    }
}
