use std::ops::Range;

use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
use rdf_trilith_iri::{Iri, IriAbsolute};
use rdf_trilith_term::Literal;
use snafu::OptionExt;

use crate::config::Config;
use crate::error::{ParseError, UnclosedFrontmatterSnafu};
use crate::store::turtle::TurtleBlock;
use crate::store::wikilink::{BodyLink, PendingLink};
use crate::store::yaml::YamlBlock;
use crate::store::{Spanned, StoredTriple, shift};

pub struct MarkdownFile {
    frontmatter: Option<FrontmatterBlock>,
    links: Vec<BodyLink>,
    body: Option<Body>,
}

enum FrontmatterBlock {
    Turtle(TurtleBlock),
    Yaml(YamlBlock),
}

struct Body {
    span: Range<usize>,
    triple: StoredTriple,
}

impl MarkdownFile {
    pub fn parse(
        text: &str,
        document: &IriAbsolute,
        config: &Config<'_>,
    ) -> Result<Self, ParseError> {
        let markdown = text.strip_prefix('\u{feff}').unwrap_or(text);
        let start = text.len() - markdown.len();
        let sections = split_frontmatter(markdown)?;
        let body_start = text.len() - sections.body.len();
        let frontmatter = sections
            .frontmatter
            .map(|raw| FrontmatterBlock::parse(raw, start, document, config))
            .transpose()?;
        let links = body_links(sections.body, body_start, document, config.link_predicate)?;
        let body = Body::parse(sections.body, body_start, document, config.body_predicate);
        Ok(MarkdownFile {
            frontmatter,
            links,
            body,
        })
    }

    pub fn spanned(&self) -> impl Iterator<Item = Spanned<'_>> {
        self.frontmatter
            .iter()
            .flat_map(FrontmatterBlock::spanned)
            .chain(self.links.iter().filter_map(BodyLink::spanned))
            .chain(self.body.iter().map(Body::spanned))
    }

    pub fn pending_links(&self) -> impl Iterator<Item = &PendingLink> {
        self.frontmatter
            .iter()
            .flat_map(FrontmatterBlock::pending_links)
            .chain(self.links.iter().filter_map(BodyLink::pending_link))
    }
}

struct Sections<'a> {
    frontmatter: Option<RawFrontmatter<'a>>,
    body: &'a str,
}

enum RawFrontmatter<'a> {
    Turtle { text: &'a str, start: usize },
    Yaml { text: String, span: Range<usize> },
}

fn split_frontmatter(markdown: &str) -> Result<Sections<'_>, ParseError> {
    match yaml_sections(markdown) {
        Some(sections) => Ok(sections),
        None => turtle_sections(markdown),
    }
}

fn yaml_sections(markdown: &str) -> Option<Sections<'_>> {
    let mut events =
        Parser::new_ext(markdown, Options::ENABLE_YAML_STYLE_METADATA_BLOCKS).into_offset_iter();
    let Some((Event::Start(Tag::MetadataBlock(_)), span)) = events.next() else {
        return None;
    };
    let text = events
        .take_while(|(event, _)| !matches!(event, Event::End(TagEnd::MetadataBlock(_))))
        .filter_map(|(event, _)| match event {
            Event::Text(text) => Some(text.into_string()),
            _ => None,
        })
        .collect();
    Some(Sections {
        body: &markdown[span.end..],
        frontmatter: Some(RawFrontmatter::Yaml { text, span }),
    })
}

fn turtle_sections(markdown: &str) -> Result<Sections<'_>, ParseError> {
    let Some(rest) = markdown.strip_prefix("---turtle").and_then(|rest| {
        rest.strip_prefix("\r\n")
            .or_else(|| rest.strip_prefix('\n'))
    }) else {
        return Ok(Sections {
            frontmatter: None,
            body: markdown,
        });
    };
    let fence = closing_fence(rest).context(UnclosedFrontmatterSnafu)?;
    let frontmatter = RawFrontmatter::Turtle {
        text: &rest[..fence.start],
        start: markdown.len() - rest.len(),
    };
    Ok(Sections {
        frontmatter: Some(frontmatter),
        body: &rest[fence.end..],
    })
}

fn closing_fence(text: &str) -> Option<Range<usize>> {
    let mut start = 0;
    for line in text.split_inclusive('\n') {
        let end = start + line.len();
        if line.trim_end() == "---" {
            return Some(start..end);
        }
        start = end;
    }
    None
}

impl FrontmatterBlock {
    fn parse(
        raw: RawFrontmatter<'_>,
        start: usize,
        document: &IriAbsolute,
        config: &Config<'_>,
    ) -> Result<Self, ParseError> {
        match raw {
            RawFrontmatter::Turtle { text, start: block } => {
                TurtleBlock::parse(text, document, start + block).map(FrontmatterBlock::Turtle)
            }
            RawFrontmatter::Yaml { text, span } => {
                YamlBlock::parse(&text, shift(span, start), document, config.context)
                    .map(FrontmatterBlock::Yaml)
            }
        }
    }

    fn spanned(&self) -> Box<dyn Iterator<Item = Spanned<'_>> + '_> {
        match self {
            FrontmatterBlock::Turtle(block) => Box::new(block.spanned()),
            FrontmatterBlock::Yaml(block) => Box::new(block.spanned()),
        }
    }

    fn pending_links(&self) -> &[PendingLink] {
        match self {
            FrontmatterBlock::Turtle(_) => &[],
            FrontmatterBlock::Yaml(block) => block.pending_links(),
        }
    }
}

fn body_links(
    body: &str,
    start: usize,
    document: &IriAbsolute,
    predicate: Option<&Iri>,
) -> Result<Vec<BodyLink>, ParseError> {
    match predicate {
        Some(predicate) => BodyLink::scan(body, start, document, predicate),
        None => Ok(Vec::new()),
    }
}

impl Body {
    fn parse(text: &str, start: usize, document: &IriAbsolute, predicate: &Iri) -> Option<Self> {
        if text.trim().is_empty() {
            return None;
        }
        let literal = Literal::Simple {
            lexical_form: text.to_owned(),
        };
        Some(Body {
            span: start..start + text.len(),
            triple: (
                document.to_owned().into(),
                predicate.to_owned(),
                literal.into(),
            ),
        })
    }

    fn spanned(&self) -> Spanned<'_> {
        Spanned {
            span: &self.span,
            triple: &self.triple,
        }
    }
}
