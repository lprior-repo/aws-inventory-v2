#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(flux, flux::refined_by(failed: bool))]
pub enum AssemblyCoverage {
    #[cfg_attr(flux, flux::variant(AssemblyCoverage[false]))]
    Complete,
    #[cfg_attr(flux, flux::variant(AssemblyCoverage[true]))]
    Partial,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, PartialEq, Eq)]
pub struct Outcome<R, E> {
    id: String,
    resources: Result<Vec<R>, E>,
}

#[cfg_attr(inventory_verus, verus_verify)]
impl<R, E> Outcome<R, E> {
    #[cfg_attr(inventory_verus, verus_spec(row => ensures row == (Outcome { id, resources }),))]
    pub(crate) fn new(id: String, resources: Result<Vec<R>, E>) -> Self {
        Self { id, resources }
    }

    #[cfg_attr(inventory_verus, verus_spec(id => ensures id@ == self.identity()@,))]
    pub fn artifact_id(&self) -> &str {
        self.id.as_str()
    }

    #[cfg_attr(inventory_verus, verus_spec(parsed => ensures
        match self.parsed() {
            Ok(resources) => parsed is Ok && parsed->Ok_0@ == resources@,
            Err(error) => parsed is Err && *parsed->Err_0 == error,
        },
    ))]
    pub fn resources(&self) -> Result<&[R], &E> {
        match &self.resources {
            Ok(resources) => Ok(resources.as_slice()),
            Err(error) => Err(error),
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, PartialEq, Eq)]
pub struct Tagged<'a, R> {
    pub artifact_id: &'a str,
    pub resource: &'a R,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, PartialEq, Eq)]
pub struct Report<R, E> {
    rows: Vec<Outcome<R, E>>,
    failed: bool,
}

#[cfg_attr(flux, flux::sig(fn(previous: bool, failed: bool) -> bool[previous || failed]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (previous || failed),))]
fn accumulate(previous: bool, failed: bool) -> bool {
    previous || failed
}

#[cfg_attr(flux, flux::sig(fn(failed: bool) -> AssemblyCoverage[failed]))]
#[cfg_attr(inventory_verus, verus_spec(state => ensures
    (state is Complete) == !failed, (state is Partial) == failed,
))]
fn coverage(failed: bool) -> AssemblyCoverage {
    if failed {
        AssemblyCoverage::Partial
    } else {
        AssemblyCoverage::Complete
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
impl<R, E> Report<R, E> {
    #[cfg_attr(inventory_verus, verus_spec(report => ensures
        report.rows@ == rows@,
        report.failed == (exists |i:int| 0 <= i < rows@.len() && #[trigger] rows@[i].resources is Err),
    ))]
    pub(crate) fn from_outcomes(rows: Vec<Outcome<R, E>>) -> Self {
        let mut failed = false;
        let mut index = 0_usize;
        #[cfg_attr(inventory_verus, verus_spec(
            invariant
                index <= rows@.len(),
                failed == (exists |i:int| 0 <= i < index && #[trigger] rows@[i].resources is Err),
            decreases rows@.len() - index,
        ))]
        while index < rows.len() && !failed {
            if let Some(row) = rows.as_slice().get(index) {
                failed = accumulate(failed, row.resources.is_err());
            }
            index = index.saturating_add(1);
        }
        Self { rows, failed }
    }

    #[cfg_attr(inventory_verus, verus_spec(state => ensures
        (state is Complete) == !self.has_failures(), (state is Partial) == self.has_failures(),
    ))]
    pub fn coverage(&self) -> AssemblyCoverage {
        coverage(self.failed)
    }

    #[cfg_attr(inventory_verus, verus_spec(rows => ensures rows@ == self.outcomes(),))]
    pub fn stacks(&self) -> &[Outcome<R, E>] {
        self.rows.as_slice()
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        match result {
            None => self.exhausted(cursor, self.rows@.len() as int),
            Some((tag, next)) => cursor.0 <= next.0 < self.rows@.len()
                && self.exhausted(cursor, next.0 as int)
                && tag.artifact_id@ == self.rows@[next.0 as int].id@
                && match self.rows@[next.0 as int].resources {
                    Err(_) => false,
                    Ok(items) => {
                        let origin = if next.0 == cursor.0 { cursor.1 as int } else { 0 };
                        origin < items@.len() && next.1 == origin + 1
                            && *tag.resource == items@[origin]
                    },
                },
        },
    ))]
    pub(crate) fn next_declaration(
        &self,
        cursor: (usize, usize),
    ) -> Option<(Tagged<'_, R>, (usize, usize))> {
        let rows = self.stacks();
        let (mut stack, mut index) = cursor;
        #[cfg_attr(inventory_verus, verus_spec(
            invariant
                rows@ == self.rows@,
                cursor.0 <= stack,
                index == (if stack == cursor.0 { cursor.1 } else { 0usize }),
                self.exhausted(cursor, stack as int),
            decreases rows@.len() - stack,
        ))]
        while stack < rows.len() {
            let row = rows.get(stack)?;
            if let Ok(items) = &row.resources {
                #[cfg(inventory_verus)]
                let _ = items.len();
                if let Some(resource) = items.as_slice().get(index) {
                    return Some((
                        Tagged {
                            artifact_id: row.id.as_str(),
                            resource,
                        },
                        (stack, index.saturating_add(1)),
                    ));
                }
            }
            stack = stack.saturating_add(1);
            index = 0;
        }
        None
    }
}

#[cfg(inventory_verus)]
verus! {
    impl<R,E> Outcome<R,E> {
        pub closed spec fn identity(&self) -> String { self.id }
        pub closed spec fn parsed(&self) -> Result<Vec<R>, E> { self.resources }
    }
    impl<R,E> Report<R,E> {
        pub closed spec fn outcomes(&self) -> Seq<Outcome<R,E>> { self.rows@ }
        pub closed spec fn has_failures(&self) -> bool { self.failed }
        closed spec fn exhausted(&self, cursor: (usize, usize), end: int) -> bool {
            forall |i:int| cursor.0 <= i < end && i < self.rows@.len() ==>
                match #[trigger] self.rows@[i].resources {
                    Err(_) => true,
                    Ok(items) => items@.len() <= (if i == cursor.0 { cursor.1 as int } else { 0 }),
                }
        }
    }
}
