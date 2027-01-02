use super::*;

fn location(query: &str) -> Location {
    Location {
        mode: ViewMode::Table,
        filter: Filter {
            query: query.to_owned(),
            ..Filter::default()
        },
        window: ChangedWithin::Any,
        selected: None,
        tags: None,
        bookmark: None,
        estate: None,
        ontology: None,
    }
}

fn queries(history: &History) -> Vec<&str> {
    history
        .entries
        .iter()
        .map(|entry| entry.filter.query.as_str())
        .collect()
}

#[test]
fn repeating_a_location_adds_one_back_step() {
    let mut history = History::default();
    for query in ["first", "first", "second"] {
        history.push(location(query));
    }
    assert_eq!(queries(&history), ["first", "second"]);
}

#[test]
fn a_full_history_drops_the_oldest_step() {
    let mut history = History::default();
    for index in 0..=LIMIT {
        history.push(location(&index.to_string()));
    }
    let expected: Vec<String> = (1..=LIMIT).map(|index| index.to_string()).collect();
    assert_eq!(queries(&history), expected);
}
