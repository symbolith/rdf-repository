use std::{iter, slice};

use rdf_trilith_iri::{Iri, IriAbsolute};
use rdf_trilith_statement::TriplePositions;

use crate::Error;
use crate::store::{StoredTriple, same};
use crate::tree::{Graph, RdfNode};

pub struct Wikilink {
    triple: StoredTriple,
}

pub struct WikilinkConfig<'a> {
    pub subject: &'a IriAbsolute,
    pub predicate: &'a Iri,
    pub target: &'a Iri,
}

impl Wikilink {
    pub fn stored_triples(&self) -> &[StoredTriple] {
        slice::from_ref(&self.triple)
    }
}

impl Graph for Wikilink {
    fn triples(&self) -> impl Iterator<Item = &impl TriplePositions> {
        iter::once(&self.triple)
    }

    fn contains(&self, triple: impl TriplePositions) -> bool {
        same(&self.triple, triple)
    }

    fn len(&self) -> usize {
        1
    }
}

impl RdfNode for Wikilink {
    type Config<'a> = WikilinkConfig<'a>;

    fn construct(config: Self::Config<'_>) -> Result<Self, Error> {
        Ok(Wikilink {
            triple: (
                config.subject.to_owned().into(),
                config.predicate.to_owned(),
                config.target.to_owned().into(),
            ),
        })
    }
}

pub fn note_link_target(destination: &str) -> Option<&str> {
    let destination = destination
        .split_once('#')
        .map_or(destination, |(path, _)| path);
    let target = destination.strip_suffix(".md")?;
    (!target.is_empty() && !target.contains(':')).then_some(target)
}
