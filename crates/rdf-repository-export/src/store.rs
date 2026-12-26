pub mod markdown;
pub mod repo;
pub mod turtle;
pub mod wikilink;
pub mod yaml;

use rdf_trilith_statement::{ObjectBuf, PredicateBuf, SubjectBuf, TriplePositions};

pub type StoredTriple = (SubjectBuf, PredicateBuf, ObjectBuf);

pub fn same(left: impl TriplePositions, right: impl TriplePositions) -> bool {
    left.subject() == right.subject()
        && left.predicate() == right.predicate()
        && left.object() == right.object()
}
