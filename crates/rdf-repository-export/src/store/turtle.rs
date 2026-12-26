pub mod statement;

use oxrdfio::{RdfFormat, RdfParser};
use rdf_trilith_iri::IriAbsolute;
use rdf_trilith_statement::{TriplePositions, from_oxrdf};
use snafu::{OptionExt, ResultExt};

use crate::store::turtle::statement::{Statement, StatementConfig};
use crate::store::{StoredTriple, same};
use crate::tree::{Graph, RdfNode};
use crate::{
    Error, GrammarSnafu, IriSnafu, RdfSnafu, TurtleParseSnafu, TurtleSyntaxSnafu, UnsupportedSnafu,
};

pub struct TurtleBlock {
    statements: Vec<Statement>,
}

pub struct TurtleConfig<'a> {
    pub text: &'a str,
    pub base: &'a IriAbsolute,
}

impl TurtleBlock {
    pub fn statements(&self) -> &[Statement] {
        &self.statements
    }

    pub fn stored_triples(&self) -> impl Iterator<Item = &StoredTriple> {
        self.statements.iter().flat_map(Statement::stored_triples)
    }
}

impl Graph for TurtleBlock {
    fn triples(&self) -> impl Iterator<Item = &impl TriplePositions> {
        self.stored_triples()
    }

    fn contains(&self, triple: impl TriplePositions) -> bool {
        self.stored_triples()
            .any(|candidate| same(candidate, &triple))
    }

    fn len(&self) -> usize {
        self.statements.iter().map(Graph::len).sum()
    }
}

impl RdfNode for TurtleBlock {
    type Config<'a> = TurtleConfig<'a>;

    fn construct(config: Self::Config<'_>) -> Result<Self, Error> {
        let mut parser = tree_sitter::Parser::new();
        parser
            .set_language(&tree_sitter_turtle::LANGUAGE.into())
            .context(GrammarSnafu)?;
        let tree = parser.parse(config.text, None).context(TurtleParseSnafu)?;
        if let Some(offset) = first_error_offset(tree.root_node()) {
            return TurtleSyntaxSnafu { offset }.fail();
        }
        let mut prologue = String::new();
        let mut statements = Vec::new();
        let mut cursor = tree.root_node().walk();
        for node in tree.root_node().named_children(&mut cursor) {
            if node.kind() != "statement" {
                continue;
            }
            let span = node.byte_range();
            let text = &config.text[span.clone()];
            let triples = if is_directive(&node) {
                prologue.push_str(text);
                prologue.push('\n');
                Vec::new()
            } else {
                parse_statement(&format!("{prologue}{text}"), config.base)?
            };
            statements.push(Statement::construct(StatementConfig { span, triples })?);
        }
        Ok(TurtleBlock { statements })
    }
}

fn is_directive(statement: &tree_sitter::Node) -> bool {
    let mut cursor = statement.walk();
    statement
        .named_children(&mut cursor)
        .any(|child| matches!(child.kind(), "base" | "prefix"))
}

fn parse_statement(text: &str, base: &IriAbsolute) -> Result<Vec<StoredTriple>, Error> {
    let base: &str = base;
    RdfParser::from_format(RdfFormat::Turtle)
        .with_base_iri(base)
        .context(IriSnafu)?
        .for_slice(text)
        .map(|quad| {
            from_oxrdf(oxrdf::Triple::from(quad.context(RdfSnafu)?)).context(UnsupportedSnafu)
        })
        .collect()
}

fn first_error_offset(node: tree_sitter::Node) -> Option<usize> {
    if !node.has_error() {
        return None;
    }
    if node.is_error() || node.is_missing() {
        return Some(node.start_byte());
    }
    let mut cursor = node.walk();
    node.children(&mut cursor)
        .find_map(|child| first_error_offset(child))
}
