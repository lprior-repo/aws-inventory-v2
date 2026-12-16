use super::{SectionId, Template, TemplateError};

const KNOWN: [&str; 4] = ["executive", "inventory", "findings", "actions"];
const UNKNOWN: [&str; 5] = ["executives", "action", "findingsx", "", "inventor"];
const ALL_NAMES: [&str; 9] = [
    "executive",
    "inventory",
    "findings",
    "actions",
    "executives",
    "action",
    "findingsx",
    "",
    "inventor",
];

fn known(name: &str) -> bool {
    KNOWN.iter().any(|candidate| *candidate == name)
}

#[kani::proof]
#[kani::unwind(24)]
fn empty_list_is_explicit_empty() {
    let result = Template::parse(&[]);
    match &result {
        Ok(template) => {
            assert!(template.is_empty());
            assert_eq!(template.sections().len(), 0);
            assert!(!template.canonical_order());
        }
        Err(_) => assert!(false),
    }
    kani::cover!(
        matches!(&result, Ok(_)),
        "empty list accepted as explicit empty"
    );
}

#[kani::proof]
#[kani::unwind(24)]
fn unknown_names_reject_with_exact_position() {
    let pick: usize = kani::any();
    kani::assume(pick < ALL_NAMES.len());
    let name = ALL_NAMES[pick];
    let result = Template::parse(&[name]);
    if known(name) {
        match result {
            Ok(template) => {
                assert_eq!(template.sections().len(), 1);
                assert_eq!(SectionId::parse(name), template.sections().get(0).copied());
            }
            Err(_) => assert!(false),
        }
    } else {
        match result {
            Err(TemplateError::UnknownSection {
                name: reported,
                index,
            }) => {
                assert_eq!(reported, name);
                assert_eq!(index, 0);
            }
            Ok(_) => assert!(false),
        }
    }
    kani::cover!(name == KNOWN[0], "known executive accepted");
    kani::cover!(name == UNKNOWN[0], "adjacent executives rejected");
    kani::cover!(name == UNKNOWN[1], "adjacent action rejected");
    kani::cover!(name == UNKNOWN[2], "suffix findingsx rejected");
    kani::cover!(name == UNKNOWN[3], "empty name rejected");
    kani::cover!(name == UNKNOWN[4], "inventor near-miss rejected");
}

#[kani::proof]
#[kani::unwind(11)]
fn ordered_list_preserves_order_and_first_unknown() {
    let length: u8 = kani::any();
    kani::assume(length <= 4);
    let choices: [u8; 4] = kani::any();
    let names = choices.map(|choice| match choice {
        0 => "executive",
        1 => "inventory",
        2 => "findings",
        3 => "actions",
        4 => "executives",
        5 => "action",
        6 => "findingsx",
        7 => "",
        _ => "inventor",
    });
    let len = usize::from(length);
    let result = Template::parse(&names[..len]);
    let first_unknown = choices[..len].iter().position(|code| *code >= 4);
    match &result {
        Ok(template) => {
            assert!(first_unknown.is_none());
            assert_eq!(template.sections().len(), len);
            for (section, choice) in template.sections().iter().zip(choices) {
                assert_eq!(section.discriminant(), choice);
            }
            assert_eq!(
                template.canonical_order(),
                len == 4 && choices == [0, 1, 2, 3]
            );
        }
        Err(TemplateError::UnknownSection { name, index }) => {
            assert_eq!(Some(*index), first_unknown);
            assert_eq!(names[*index], name.as_str());
        }
    }
    kani::cover!(
        len == 0 && result.is_ok(),
        "empty list accepted as explicit empty"
    );
    kani::cover!(
        len == 4 && choices == [0, 1, 2, 3] && result.is_ok(),
        "canonical order"
    );
    kani::cover!(
        first_unknown == Some(0) && result.is_err(),
        "unknown at first position"
    );
    kani::cover!(
        first_unknown == Some(3) && result.is_err(),
        "unknown at last position"
    );
    kani::cover!(
        first_unknown == Some(2) && result.is_err(),
        "unknown after two accepted slots"
    );
}

#[kani::proof]
#[kani::unwind(24)]
fn canonical_parse_matches_canonical_order_core() {
    let result = Template::parse(&["executive", "inventory", "findings", "actions"]);
    match result {
        Ok(template) => {
            assert!(template.canonical_order());
            assert_eq!(template.sections().len(), 4);
        }
        Err(_) => assert!(false),
    }
    let perturbed = ["executive", "inventory", "findingsx", "actions"];
    assert!(matches!(
        Template::parse(&perturbed),
        Err(TemplateError::UnknownSection { index: 2, .. })
    ));
    let swapped = ["inventory", "executive", "findings", "actions"];
    match Template::parse(&swapped) {
        Ok(template) => assert!(!template.canonical_order()),
        Err(_) => assert!(false),
    }
    let short = ["executive", "inventory", "findings"];
    match Template::parse(&short) {
        Ok(template) => assert!(!template.canonical_order()),
        Err(_) => assert!(false),
    }
}
