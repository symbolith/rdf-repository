pub use rdf_trilith_statement::{Graph, TriplePositions};

pub trait GraphLocations: Graph {
    type Location<'a>
    where
        Self: 'a;

    fn locations(&self, triple: impl TriplePositions) -> impl Iterator<Item = Self::Location<'_>>;
}
