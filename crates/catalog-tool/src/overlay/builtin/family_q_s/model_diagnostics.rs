use super::super::super::model_defer::DiagnosticFormat;

type Names = &'static [&'static str];
type Service = &'static str;

macro_rules! modeled_operations {
    ($($service:literal => {
        selectors: [$($selector:ident),* $(,)?],
        tags: [$($tag:ident),* $(,)?],
    },)+) => {
        pub(super) const ENTRIES: &[(super::Service, super::Names, super::Names)] = &[
            $(($service, &[$(stringify!($selector)),*], &[$(stringify!($tag)),*])),+
        ];
    };
}

mod part1;
mod part2;

pub(in crate::overlay::builtin) fn groups()
-> impl Iterator<Item = (Service, Names, DiagnosticFormat)> {
    MODELED
        .iter()
        .flat_map(|entries| entries.iter())
        .flat_map(|&(service, selectors, tags)| {
            [
                (service, selectors, DiagnosticFormat::RequiredSelectors),
                (service, tags, DiagnosticFormat::TagObservation),
            ]
            .into_iter()
            .filter(|(_, names, _)| !names.is_empty())
        })
}

pub(super) fn for_service(service: &str) -> impl Iterator<Item = &'static str> {
    let lists = MODELED
        .iter()
        .flat_map(|entries| entries.iter())
        .find(|&&(name, _, _)| name == service);
    lists
        .into_iter()
        .flat_map(|&(_, selectors, tags)| selectors.iter().chain(tags).copied())
}

const MODELED: &[&[(Service, Names, Names)]] = &[part1::ENTRIES, part2::ENTRIES];
