pub mod statement;

use oxrdfio::{RdfFormat, RdfParser};
use rdf_trilith_iri::IriAbsolute;
use rdf_trilith_statement::from_oxrdf;
use snafu::{OptionExt, ResultExt};

use crate::error::{
    GrammarSnafu, IriSnafu, ParseError, RdfSnafu, TurtleParseSnafu, TurtleSyntaxSnafu,
    UnsupportedSnafu,
};
use crate::store::turtle::statement::Statement;
use crate::store::{Spanned, StoredTriple, shift};

pub struct TurtleBlock {
    statements: Vec<Statement>,
}

impl TurtleBlock {
    pub fn parse(text: &str, base: &IriAbsolute, start: usize) -> Result<Self, ParseError> {
        let mut parser = tree_sitter::Parser::new();
        parser
            .set_language(&tree_sitter_turtle::LANGUAGE.into())
            .context(GrammarSnafu)?;
        let tree = parser.parse(text, None).context(TurtleParseSnafu)?;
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
            let source = &text[span.clone()];
            let triples = if is_directive(&node) {
                prologue.push_str(source);
                prologue.push('\n');
                Vec::new()
            } else {
                parse_statement(&format!("{prologue}{source}"), base)?
            };
            statements.push(Statement {
                span: shift(span, start),
                triples,
            });
        }
        Ok(TurtleBlock { statements })
    }

    pub fn spanned(&self) -> impl Iterator<Item = Spanned<'_>> {
        self.statements.iter().flat_map(Statement::spanned)
    }
}

fn is_directive(statement: &tree_sitter::Node) -> bool {
    let mut cursor = statement.walk();
    statement
        .named_children(&mut cursor)
        .any(|child| matches!(child.kind(), "base" | "prefix"))
}

fn parse_statement(text: &str, base: &IriAbsolute) -> Result<Vec<StoredTriple>, ParseError> {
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
