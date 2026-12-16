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
#[kani::unwind(24)]
fn ordered_list_preserves_order_and_first_unknown() {
    let len: usize = kani::any();
    kani::assume(len <= 4);
    let mut names: [&str; 4] = ["executive"; 4];
    let mut index = 0;
    let mut first_unknown: Option<usize> = None;
    while index < len {
        let pick: usize = kani::any();
        kani::assume(pick < ALL_NAMES.len());
        names[index] = ALL_NAMES[pick];
        if !known(names[index]) && first_unknown.is_none() {
            first_unknown = Some(index);
        }
        index += 1;
    }
    let result = Template::parse(&names[..len]);
    let empty_accepted = matches!(&result, Ok(template) if template.is_empty());
    let canonical_order_preserved = len == 4
        && first_unknown.is_none()
        && matches!(&result, Ok(template) if template.canonical_order());
    let unknown_first = first_unknown == Some(0);
    let unknown_last = first_unknown == Some(len.saturating_sub(1)) && len >= 1;
    let unknown_after_two = first_unknown == Some(2);
    match first_unknown {
        None => match result {
            Ok(template) => {
                assert_eq!(template.sections().len(), len);
                let mut name_iter = names.iter();
                for section in template.sections() {
                    let name = name_iter.next().copied().unwrap_or("");
                    assert_eq!(SectionId::parse(name), Some(*section));
                }
            }
            Err(_) => assert!(false),
        },
        Some(position) => match result {
            Err(TemplateError::UnknownSection {
                name: reported,
                index: reported_index,
            }) => {
                assert_eq!(reported_index, position);
                assert_eq!(reported, names[position]);
            }
            Ok(_) => assert!(false),
        },
    }
    kani::cover!(
        len == 0 && empty_accepted,
        "empty list accepted as explicit empty"
    );
    kani::cover!(
        canonical_order_preserved,
        "canonical four-section order preserved"
    );
    kani::cover!(unknown_first, "unknown at first position");
    kani::cover!(unknown_last, "unknown at last position");
    kani::cover!(unknown_after_two, "unknown after two accepted slots");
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
    let mut perturbed = ["executive", "inventory", "findings", "actions"];
    perturbed[2] = "findingsx";
    match Template::parse(&perturbed) {
        Ok(template) => assert!(!template.canonical_order()),
        Err(_) => assert!(false),
    }
    let swapped = ["inventory", "executive", "findings", "actions"];
    match Template::parse(&swapped) {
        Ok(template) => assert!(!template.canonical_order()),
        Err(_) => assert!(false),
    }
    let mut short = ["executive", "inventory", "findings"];
    match Template::parse(&short) {
        Ok(template) => assert!(!template.canonical_order()),
        Err(_) => assert!(false),
    }
}
