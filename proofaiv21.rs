use vstd::prelude::*;

#[cfg(inventory_verus)]
#[path = "crates/assessment/src/maps/drawio/decision.rs"]
mod drawio_decision;

verus! {

#[derive(PartialEq, Eq)]
enum Admission {
    Accepted,
    Rejected,
}

fn byte_decision(actual: usize, limit: usize) -> (decision: Admission)
    ensures decision == (if actual <= limit { Admission::Accepted } else { Admission::Rejected }),
{
    if drawio_decision::output_admitted(actual, limit) {
        Admission::Accepted
    } else {
        Admission::Rejected
    }
}

fn xml_classification(value: u32) -> (valid: bool)
    ensures valid == drawio_decision::xml_character_admitted_spec(value),
{
    drawio_decision::xml_character_admitted(value)
}

fn serializer_character(value: u32) -> (decision: Option<drawio_decision::XmlCharacterEmission>)
    ensures
        decision.is_some() == drawio_decision::xml_character_admitted_spec(value),
        decision matches Some(emission) ==> emission.kind == match drawio_decision::xml_escape_kind_spec(value) {
            Some(kind) => kind,
            None => drawio_decision::XmlEscapeKind::Plain,
        },
        decision matches Some(emission) ==> emission.byte_len == match drawio_decision::escaped_xml_character_size_spec(value) {
            Some(size) => size,
            None => 0,
        },
        decision matches Some(emission) ==> emission.entity.is_some() == drawio_decision::xml_escape_entity_present_spec(value),
{
    drawio_decision::xml_character_emission(value)
}

fn identity_component_end(current: usize, length: usize) -> (end: Option<usize>)
    ensures
        end.is_some() == (current as int + length as int * 2
            + drawio_decision::IDENTITY_LENGTH_DIGITS as int + 1 <= usize::MAX as int),
        end matches Some(value) ==> value as int == current as int + length as int * 2
            + drawio_decision::IDENTITY_LENGTH_DIGITS as int + 1,
{
    drawio_decision::checked_identity_end(current, length)
}

fn identity_length_digit(length: usize, position: usize) -> (digit: Option<u8>)
    ensures
        digit.is_some() == ((position as int) < drawio_decision::IDENTITY_LENGTH_DIGITS as int),
        digit matches Some(value) ==> value >= 48 && value <= 57
            || value >= 97 && value <= 102,
{
    drawio_decision::identity_length_hex_digit(length, position)
}

fn hexadecimal_nibble(value: u8) -> (digit: u8)
    requires value <= 15,
    ensures
        digit >= 48 && digit <= 57 || digit >= 97 && digit <= 102,
        value <= 9 ==> digit as int == 48 + value as int,
        value > 9 ==> digit as int == 87 + value as int,
{
    drawio_decision::hexadecimal_nibble(value)
}


fn hexadecimal_byte(value: u8) -> (digits: (u8, u8))
    ensures
        digits.0 >= 48 && digits.0 <= 57 || digits.0 >= 97 && digits.0 <= 102,
        digits.1 >= 48 && digits.1 <= 57 || digits.1 >= 97 && digits.1 <= 102,
{
    drawio_decision::hexadecimal_byte_digits(value)
}

fn directed_source_survives<'a>(
    source: Option<[&'a str; 4]>,
    target: Option<[&'a str; 4]>,
) -> (endpoints: Option<drawio_decision::DirectedEndpoints<'a>>)
    ensures
        endpoints.is_some() == source.is_some(),
        endpoints matches Some(result) ==> source matches Some(actual)
            && result.source[0] == actual[0]
            && result.source[1] == actual[1]
            && result.source[2] == actual[2]
            && result.source[3] == actual[3],
        endpoints matches Some(result) ==> target matches Some(actual)
            ==> result.target matches Some(rendered)
                && rendered[0] == actual[0]
                && rendered[1] == actual[1]
                && rendered[2] == actual[2]
                && rendered[3] == actual[3],
        endpoints matches Some(result) ==> target.is_none() ==> result.target.is_none(),
{
    drawio_decision::directed_endpoints(source, target)
}

fn bounded_evidence(count: usize) -> (admitted: bool)
    ensures admitted == (count <= 64),
{
    drawio_decision::evidence_count_admitted(count)
}

fn rendered_identity_size(fields: [&str; 4]) -> (size: Option<usize>)
    ensures
        size.is_some() == (1 + 2 * (fields[0].len() as int + fields[1].len() as int
            + fields[2].len() as int + fields[3].len() as int)
            + 4 * (drawio_decision::IDENTITY_LENGTH_DIGITS as int + 1) <= usize::MAX as int),
        size matches Some(value) ==> value as int == 1
            + 2 * (fields[0].len() as int + fields[1].len() as int
                + fields[2].len() as int + fields[3].len() as int)
            + 4 * (drawio_decision::IDENTITY_LENGTH_DIGITS as int + 1),
{
    drawio_decision::identity_fields_size(fields)
}
}
