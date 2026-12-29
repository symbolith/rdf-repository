use std::ops::Range;

use oxrdfio::{JsonLdProfileSet, RdfFormat, RdfParser};
use rdf_trilith_iri::IriAbsolute;
use rdf_trilith_links::{Link, Target};
use rdf_trilith_statement::from_oxrdf;
use snafu::{OptionExt, ResultExt};

use crate::error::{
    ContextSyntaxSnafu, Error, InvalidContextSnafu, IriSnafu, JsonLdDocumentSnafu, LinkSnafu,
    NotJsonCompatibleSnafu, ParseError, RdfSnafu, UnmappedKeySnafu, UnsupportedSnafu, YamlSnafu,
};
use crate::store::wikilink::PendingLink;
use crate::store::{Spanned, StoredTriple};

pub struct YamlBlock {
    span: Range<usize>,
    triples: Vec<StoredTriple>,
    pending_links: Vec<PendingLink>,
}

pub struct JsonLdContext(serde_json::Map<String, serde_json::Value>);

impl YamlBlock {
    pub fn parse(
        text: &str,
        span: Range<usize>,
        subject: &IriAbsolute,
        context: &JsonLdContext,
    ) -> Result<Self, ParseError> {
        let yaml = serde_yaml::from_str(text).context(YamlSnafu)?;
        if matches!(yaml, serde_yaml::Value::Null) {
            return Ok(YamlBlock {
                span,
                triples: Vec::new(),
                pending_links: Vec::new(),
            });
        }
        let serde_json::Value::Object(properties) = yaml_to_json(yaml)? else {
            return NotJsonCompatibleSnafu.fail();
        };
        let document = json_ld_document(properties, subject, context)?;
        let (placeholders, triples): (Vec<_>, Vec<_>) = json_ld_triples(&document, subject)?
            .into_iter()
            .partition(|(_, _, object)| PendingLink::is_placeholder(object));
        let pending_links = placeholders
            .into_iter()
            .filter_map(|triple| PendingLink::from_placeholder(triple, span.clone()))
            .collect();
        Ok(YamlBlock {
            span,
            triples,
            pending_links,
        })
    }

    pub fn spanned(&self) -> impl Iterator<Item = Spanned<'_>> {
        self.triples.iter().map(|triple| Spanned {
            span: &self.span,
            triple,
        })
    }

    pub fn pending_links(&self) -> &[PendingLink] {
        &self.pending_links
    }
}

fn json_ld_document(
    properties: serde_json::Map<String, serde_json::Value>,
    subject: &IriAbsolute,
    context: &JsonLdContext,
) -> Result<String, ParseError> {
    let terms = &context.0;
    let properties = properties
        .into_iter()
        .map(|(key, value)| property(key, value, terms, subject))
        .collect::<Result<serde_json::Map<_, _>, _>>()?;
    let mut document = serde_json::Map::new();
    document.insert(
        "@context".to_string(),
        serde_json::Value::Object(terms.clone()),
    );
    document.insert("@id".to_string(), subject.to_string().into());
    document.extend(properties);
    serde_json::to_string(&document).context(JsonLdDocumentSnafu)
}

fn property(
    key: String,
    value: serde_json::Value,
    terms: &serde_json::Map<String, serde_json::Value>,
    document: &IriAbsolute,
) -> Result<(String, serde_json::Value), ParseError> {
    let term = terms.get(&key).context(UnmappedKeySnafu { key: &key })?;
    let value = if iri_term(term) {
        with_link_iris(value, document)?
    } else {
        value
    };
    Ok((key, value))
}

fn json_ld_triples(document: &str, subject: &IriAbsolute) -> Result<Vec<StoredTriple>, ParseError> {
    let subject: &str = subject;
    let format = RdfFormat::JsonLd {
        profile: JsonLdProfileSet::empty(),
    };
    RdfParser::from_format(format)
        .with_base_iri(subject)
        .context(IriSnafu)?
        .for_slice(document)
        .map(|quad| {
            from_oxrdf(oxrdf::Triple::from(quad.context(RdfSnafu)?)).context(UnsupportedSnafu)
        })
        .collect()
}

impl JsonLdContext {
    pub fn new(value: serde_json::Value) -> Result<Self, Error> {
        let serde_json::Value::Object(terms) = value else {
            return InvalidContextSnafu.fail();
        };
        let document = serde_json::json!({ "@context": &terms }).to_string();
        let format = RdfFormat::JsonLd {
            profile: JsonLdProfileSet::empty(),
        };
        RdfParser::from_format(format)
            .for_slice(&document)
            .try_for_each(|quad| quad.map(drop))
            .context(ContextSyntaxSnafu)?;
        Ok(JsonLdContext(terms))
    }
}

fn iri_term(term: &serde_json::Value) -> bool {
    term.as_object()
        .and_then(|term| term.get("@type"))
        .is_some_and(|kind| kind == "@id")
}

fn yaml_to_json(value: serde_yaml::Value) -> Result<serde_json::Value, ParseError> {
    match value {
        serde_yaml::Value::Null => Ok(serde_json::Value::Null),
        serde_yaml::Value::Bool(boolean) => Ok(serde_json::Value::Bool(boolean)),
        serde_yaml::Value::Number(number) => {
            if let Some(integer) = number.as_i64() {
                Ok(integer.into())
            } else if let Some(unsigned) = number.as_u64() {
                Ok(unsigned.into())
            } else {
                number
                    .as_f64()
                    .and_then(serde_json::Number::from_f64)
                    .map(serde_json::Value::Number)
                    .context(NotJsonCompatibleSnafu)
            }
        }
        serde_yaml::Value::String(string) => Ok(serde_json::Value::String(string)),
        serde_yaml::Value::Sequence(sequence) => Ok(serde_json::Value::Array(
            sequence
                .into_iter()
                .map(yaml_to_json)
                .collect::<Result<_, _>>()?,
        )),
        serde_yaml::Value::Mapping(mapping) => Ok(serde_json::Value::Object(
            mapping
                .into_iter()
                .map(yaml_entry_to_json)
                .collect::<Result<_, _>>()?,
        )),
        serde_yaml::Value::Tagged(_) => NotJsonCompatibleSnafu.fail(),
    }
}

fn yaml_entry_to_json(
    (key, value): (serde_yaml::Value, serde_yaml::Value),
) -> Result<(String, serde_json::Value), ParseError> {
    let serde_yaml::Value::String(key) = key else {
        return NotJsonCompatibleSnafu.fail();
    };
    Ok((key, yaml_to_json(value)?))
}

fn with_link_iris(
    value: serde_json::Value,
    document: &IriAbsolute,
) -> Result<serde_json::Value, ParseError> {
    match value {
        serde_json::Value::String(string) => {
            let iri = link_iri(&string, document)?;
            Ok(serde_json::Value::String(iri.unwrap_or(string)))
        }
        serde_json::Value::Array(values) => values
            .into_iter()
            .map(|value| with_link_iris(value, document))
            .collect::<Result<_, _>>()
            .map(serde_json::Value::Array),
        serde_json::Value::Object(map) => map
            .into_iter()
            .map(|(key, value)| Ok((key, with_link_iris(value, document)?)))
            .collect::<Result<_, _>>()
            .map(serde_json::Value::Object),
        other => Ok(other),
    }
}

fn link_iri(value: &str, document: &IriAbsolute) -> Result<Option<String>, ParseError> {
    use rdf_trilith_links::ParseError::{NotAutolink, NotLink, NotMarkdownLink, NotWikiLink};
    match Link::parse(value) {
        Ok(link) => Ok(Some(target_iri(&link.target, document))),
        Err(NotLink | NotMarkdownLink | NotWikiLink | NotAutolink) => Ok(None),
        Err(source) => Err(source).context(LinkSnafu { link: value }),
    }
}

fn target_iri(target: &Target, document: &IriAbsolute) -> String {
    match target {
        Target::Key(key) => PendingLink::placeholder(key),
        Target::Relative(iri) => iri.resolve(document).to_string(),
        Target::Absolute(iri) => iri.to_string(),
        Target::Empty => document.to_string(),
    }
}
