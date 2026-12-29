use std::ops::Range;

use pulldown_cmark::{Event, LinkType, Options, Parser, Tag};
use rdf_trilith_iri::{Iri, IriAbsolute, IriBuf};
use rdf_trilith_links::{Key, KeyBuf, Link, Target};
use rdf_trilith_statement::{ObjectBuf, PredicateBuf, SubjectBuf};
use snafu::ResultExt;

use crate::error::{LinkSnafu, ParseError};
use crate::store::keys::Keys;
use crate::store::{Spanned, StoredTriple, shift};

pub enum BodyLink {
    Resolved(Wikilink),
    Pending(PendingLink),
}

pub struct Wikilink {
    span: Range<usize>,
    triple: StoredTriple,
}

pub struct PendingLink {
    span: Range<usize>,
    subject: SubjectBuf,
    predicate: PredicateBuf,
    key: KeyBuf,
}

const KEY_PLACEHOLDER: &str = "urn:rdf-repository:key:";

impl BodyLink {
    pub fn scan(
        body: &str,
        start: usize,
        document: &IriAbsolute,
        predicate: &Iri,
    ) -> Result<Vec<Self>, ParseError> {
        Link::scan(body)
            .map(|(link, span)| (link.map(|link| link.target), span))
            .chain(reference_targets(body))
            .map(|(target, span)| {
                let target = target.context(LinkSnafu {
                    link: &body[span.clone()],
                })?;
                Ok(BodyLink::new(
                    &target,
                    shift(span, start),
                    document,
                    predicate,
                ))
            })
            .collect()
    }

    fn new(target: &Target, span: Range<usize>, document: &IriAbsolute, predicate: &Iri) -> Self {
        let subject = document.to_owned().into();
        let predicate = predicate.to_owned();
        let object = match target {
            Target::Key(key) => {
                return BodyLink::Pending(PendingLink::new(span, subject, predicate, key));
            }
            Target::Relative(iri) => iri.resolve(document),
            Target::Absolute(iri) => iri.clone(),
            Target::Empty => document.to_owned().into(),
        };
        BodyLink::Resolved(Wikilink::new(span, subject, predicate, object))
    }

    pub fn spanned(&self) -> Option<Spanned<'_>> {
        match self {
            BodyLink::Resolved(link) => Some(link.spanned()),
            BodyLink::Pending(_) => None,
        }
    }

    pub fn pending_link(&self) -> Option<&PendingLink> {
        match self {
            BodyLink::Resolved(_) => None,
            BodyLink::Pending(link) => Some(link),
        }
    }
}

fn reference_targets(
    body: &str,
) -> impl Iterator<Item = (Result<Target, rdf_trilith_links::ParseError>, Range<usize>)> {
    Parser::new_ext(body, Options::ENABLE_WIKILINKS)
        .into_offset_iter()
        .filter_map(|(event, span)| {
            let Event::Start(Tag::Link {
                link_type,
                dest_url,
                ..
            }) = event
            else {
                return None;
            };
            let target = reference_target(link_type, &dest_url)?;
            Some((target, reference_span(link_type, span)))
        })
}

fn reference_target(
    link_type: LinkType,
    destination: &str,
) -> Option<Result<Target, rdf_trilith_links::ParseError>> {
    let reference = matches!(
        link_type,
        LinkType::Reference | LinkType::Collapsed | LinkType::Shortcut
    );
    reference.then(|| Target::parse(destination).map_err(Into::into))
}

fn reference_span(link_type: LinkType, span: Range<usize>) -> Range<usize> {
    match link_type {
        LinkType::Collapsed => span.start..span.end + "[]".len(),
        _ => span,
    }
}

impl Wikilink {
    fn new(
        span: Range<usize>,
        subject: SubjectBuf,
        predicate: PredicateBuf,
        object: IriBuf,
    ) -> Self {
        Wikilink {
            span,
            triple: (subject, predicate, object.into()),
        }
    }

    pub fn spanned(&self) -> Spanned<'_> {
        Spanned {
            span: &self.span,
            triple: &self.triple,
        }
    }
}

impl PendingLink {
    fn new(span: Range<usize>, subject: SubjectBuf, predicate: PredicateBuf, key: &Key) -> Self {
        PendingLink {
            span,
            subject,
            predicate,
            key: key.to_owned(),
        }
    }

    pub fn placeholder(key: &Key) -> String {
        let digits: String = key.bytes().map(|byte| format!("{byte:02x}")).collect();
        format!("{KEY_PLACEHOLDER}{digits}")
    }

    pub fn is_placeholder(object: &ObjectBuf) -> bool {
        placeholder_key(object).is_some()
    }

    pub fn from_placeholder(
        (subject, predicate, object): StoredTriple,
        span: Range<usize>,
    ) -> Option<Self> {
        let key = placeholder_key(&object)?;
        Some(PendingLink::new(span, subject, predicate, &key))
    }

    pub fn key(&self) -> &Key {
        &self.key
    }

    pub fn resolve(&self, keys: &Keys) -> Vec<Wikilink> {
        keys.resources(&self.key)
            .iter()
            .map(|resource| self.link_to(resource))
            .collect()
    }

    fn link_to(&self, resource: &IriBuf) -> Wikilink {
        let subject = self.subject.clone();
        let predicate = self.predicate.clone();
        Wikilink::new(self.span.clone(), subject, predicate, resource.clone())
    }
}

fn placeholder_key(object: &ObjectBuf) -> Option<KeyBuf> {
    let ObjectBuf::Iri(iri) = object else {
        return None;
    };
    let digits = iri.strip_prefix(KEY_PLACEHOLDER)?;
    let bytes = digits
        .as_bytes()
        .chunks(2)
        .map(hexadecimal_byte)
        .collect::<Option<Vec<_>>>()?;
    KeyBuf::new(&String::from_utf8(bytes).ok()?).ok()
}

fn hexadecimal_byte(digits: &[u8]) -> Option<u8> {
    u8::from_str_radix(str::from_utf8(digits).ok()?, 16).ok()
}
