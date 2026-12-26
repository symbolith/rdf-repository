use std::ops::Range;

use rdf_trilith_statement::TriplePositions;

use crate::Error;
use crate::store::{StoredTriple, same};
use crate::tree::{Graph, RdfNode};

pub struct Statement {
    pub span: Range<usize>,
    triples: Vec<StoredTriple>,
}

pub struct StatementConfig {
    pub span: Range<usize>,
    pub triples: Vec<StoredTriple>,
}

impl Statement {
    pub fn stored_triples(&self) -> &[StoredTriple] {
        &self.triples
    }
}

impl Graph for Statement {
    fn triples(&self) -> impl Iterator<Item = &impl TriplePositions> {
        self.triples.iter()
    }

    fn contains(&self, triple: impl TriplePositions) -> bool {
        self.triples
            .iter()
            .any(|candidate| same(candidate, &triple))
    }

    fn len(&self) -> usize {
        self.triples.len()
    }
}

impl RdfNode for Statement {
    type Config<'a> = StatementConfig;

    fn construct(config: Self::Config<'_>) -> Result<Self, Error> {
        Ok(Statement {
            span: config.span,
            triples: config.triples,
        })
    }
}
