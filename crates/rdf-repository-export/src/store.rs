pub mod keys;
pub mod markdown;
pub mod repo;
pub mod turtle;
pub mod wikilink;
pub mod yaml;

use std::ops::Range;

use rdf_trilith_statement::{ObjectBuf, PredicateBuf, SubjectBuf};

pub type StoredTriple = (SubjectBuf, PredicateBuf, ObjectBuf);

pub struct Spanned<'a> {
    pub span: &'a Range<usize>,
    pub triple: &'a StoredTriple,
}

pub fn shift(span: Range<usize>, offset: usize) -> Range<usize> {
    span.start + offset..span.end + offset
}
