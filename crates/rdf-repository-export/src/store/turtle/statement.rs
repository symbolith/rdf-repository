use std::ops::Range;

use crate::store::{Spanned, StoredTriple};

pub struct Statement {
    pub span: Range<usize>,
    pub triples: Vec<StoredTriple>,
}

impl Statement {
    pub fn spanned(&self) -> impl Iterator<Item = Spanned<'_>> {
        self.triples.iter().map(|triple| Spanned {
            span: &self.span,
            triple,
        })
    }
}
