use inventory_assessment::report::template::{SectionId, Template, TemplateError};

const CANONICAL: [&str; 4] = ["executive", "inventory", "findings", "actions"];

fn parse_ok(names: &[&str]) -> Template {
    let result = Template::parse(names);
    assert!(result.is_ok(), "unexpected parse failure: {result:?}");
    match result {
        Ok(template) => template,
        Err(_) => Template::empty(),
    }
}

fn render_order(template: &Template) -> Vec<&'static str> {
    template
        .sections()
        .iter()
        .map(|section| section.name())
        .collect()
}

#[test]
fn canonical_template_parses_to_same_ordered_identifiers() {
    let template = parse_ok(&CANONICAL);
    assert_eq!(
        template.sections(),
        [
            SectionId::Executive,
            SectionId::Inventory,
            SectionId::Findings,
            SectionId::Actions
        ]
        .as_slice()
    );
    assert_eq!(render_order(&template), CANONICAL.to_vec());
    assert!(template.canonical_order());
    for section in template.sections() {
        assert_eq!(SectionId::parse(section.name()), Some(*section));
    }
}

#[test]
fn unknown_identifier_rejects_immediately_after_success() {
    let good = parse_ok(&CANONICAL);
    let rejected = Template::parse(&["executive", "executives", "findings"]);
    assert_eq!(
        rejected,
        Err(TemplateError::UnknownSection {
            name: "executives".to_string(),
            index: 1,
        })
    );
    assert_eq!(Template::parse(&CANONICAL), Ok(good));
    let cases: [(&[&str], &str, usize); 5] = [
        (&["executives", "inventory"], "executives", 0),
        (&["inventory", "Action"], "Action", 1),
        (&["inventory", "findings", "findingsx"], "findingsx", 2),
        (&["", "actions"], "", 0),
        (&["actions", "inventor"], "inventor", 1),
    ];
    for (names, expected_name, expected_index) in cases {
        assert_eq!(
            Template::parse(names),
            Err(TemplateError::UnknownSection {
                name: expected_name.to_string(),
                index: expected_index,
            })
        );
    }
}

#[test]
fn empty_section_list_is_explicit_empty_and_remains_empty() {
    let empty = parse_ok(&[]);
    assert!(empty.is_empty());
    assert_eq!(empty.sections().len(), 0);
    assert!(!empty.canonical_order());
    assert_eq!(render_order(&empty), Vec::<&'static str>::new());
    assert_eq!(Template::parse(&[]), Ok(empty.clone()));
    assert_eq!(render_order(&parse_ok(&[])), Vec::<&'static str>::new());
}

#[test]
fn caller_renders_sections_in_template_order() {
    let template = parse_ok(&CANONICAL);
    assert_eq!(
        render_order(&template),
        vec!["executive", "inventory", "findings", "actions"]
    );
    let rendered;
    match Template::parse(&["findings", "billing"]) {
        Err(TemplateError::UnknownSection { name, index }) => {
            assert_eq!(name, "billing");
            assert_eq!(index, 1);
            rendered = Vec::new();
        }
        Ok(partial) => {
            rendered = render_order(&partial);
        }
    }
    assert!(rendered.is_empty());
    assert_eq!(
        render_order(&parse_ok(&CANONICAL)),
        vec!["executive", "inventory", "findings", "actions"]
    );
}
