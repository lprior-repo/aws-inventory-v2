mod decision;

use decision::{
    DISC_ACTIONS, DISC_EXECUTIVE, DISC_FINDINGS, DISC_INVENTORY, UNKNOWN_DISC, admits_section,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SectionId {
    Executive,
    Inventory,
    Findings,
    Actions,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TemplateError {
    #[error("unknown report section {name:?} at position {index}")]
    UnknownSection { name: String, index: usize },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Template {
    sections: Vec<SectionId>,
}

impl SectionId {
    const ALL: [SectionId; 4] = [
        SectionId::Executive,
        SectionId::Inventory,
        SectionId::Findings,
        SectionId::Actions,
    ];

    #[must_use]
    pub fn parse(name: &str) -> Option<SectionId> {
        let code = Self::discriminant_of(name);
        if admits_section(code) {
            Self::ALL.get(usize::from(code)).copied()
        } else {
            None
        }
    }

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            SectionId::Executive => "executive",
            SectionId::Inventory => "inventory",
            SectionId::Findings => "findings",
            SectionId::Actions => "actions",
        }
    }

    #[must_use]
    pub fn discriminant(self) -> u8 {
        match self {
            SectionId::Executive => DISC_EXECUTIVE,
            SectionId::Inventory => DISC_INVENTORY,
            SectionId::Findings => DISC_FINDINGS,
            SectionId::Actions => DISC_ACTIONS,
        }
    }

    fn discriminant_of(name: &str) -> u8 {
        if name == "executive" {
            DISC_EXECUTIVE
        } else if name == "inventory" {
            DISC_INVENTORY
        } else if name == "findings" {
            DISC_FINDINGS
        } else if name == "actions" {
            DISC_ACTIONS
        } else {
            UNKNOWN_DISC
        }
    }
}

impl Template {
    pub fn parse(names: &[&str]) -> Result<Self, TemplateError> {
        let mut sections = Vec::with_capacity(names.len());
        for (index, name) in names.iter().enumerate() {
            let section = SectionId::parse(name).ok_or_else(|| TemplateError::UnknownSection {
                name: (*name).to_owned(),
                index,
            })?;
            sections.push(section);
        }
        Ok(Self { sections })
    }

    #[must_use]
    pub fn empty() -> Self {
        Self {
            sections: Vec::new(),
        }
    }

    #[must_use]
    pub fn sections(&self) -> &[SectionId] {
        &self.sections
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.sections.is_empty()
    }

    #[must_use]
    pub fn canonical_order(&self) -> bool {
        match self.sections.as_slice() {
            [a, b, c, d] => decision::canonical_order(
                a.discriminant(),
                b.discriminant(),
                c.discriminant(),
                d.discriminant(),
            ),
            _ => false,
        }
    }
}

#[cfg(kani)]
mod proofs;
