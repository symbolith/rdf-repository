use std::ffi::OsStr;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::{env, fs, iter};

use rdf_trilith_iri::{IriAbsolute, IriAbsoluteBuf, IriBuf, IriRelative};
use rdf_trilith_links::{Key, KeyBuf};
use rdf_trilith_statement::TriplePositions;
use snafu::{OptionExt, ResultExt};

use crate::config::Config;
use crate::error::{
    Error, ParseError, ParseSnafu, ReadSnafu, ResolveSnafu, Utf8PathSnafu, WorkingDirectorySnafu,
};
use crate::store::keys::Keys;
use crate::store::markdown::MarkdownFile;
use crate::store::turtle::TurtleBlock;
use crate::store::wikilink::{PendingLink, Wikilink};
use crate::store::{Spanned, StoredTriple};
use crate::tree::{Graph, GraphLocations};

pub struct RdfRepository {
    files: Vec<File>,
    keys: Keys,
}

pub struct Location<'a> {
    pub path: &'a Path,
    pub span: Range<usize>,
}

pub enum KeyLink<'a> {
    Resolved {
        path: &'a Path,
        key: &'a Key,
        resources: &'a [IriBuf],
    },
    Unresolved {
        path: &'a Path,
        key: &'a Key,
    },
}

pub struct ParsedFile {
    path: PathBuf,
    document: IriAbsoluteBuf,
    content: Content,
}

struct File {
    path: PathBuf,
    content: Content,
    key_links: Vec<Wikilink>,
}

enum Content {
    Markdown(MarkdownFile),
    Turtle(TurtleBlock),
}

enum Syntax {
    Markdown,
    Turtle,
}

struct Located<'a> {
    location: Location<'a>,
    triple: &'a StoredTriple,
}

impl RdfRepository {
    pub fn construct(config: &Config<'_>) -> Result<Self, Error> {
        let parsed = parse_files(config)?;
        let keys = Keys::find(&parsed);
        let files = resolve_key_links(parsed, &keys);
        Ok(RdfRepository { files, keys })
    }

    pub fn key_links(&self) -> impl Iterator<Item = KeyLink<'_>> {
        self.files
            .iter()
            .flat_map(|file| file.key_links(&self.keys))
    }

    fn located(&self) -> impl Iterator<Item = Located<'_>> {
        self.files.iter().flat_map(File::located)
    }
}

fn parse_files(config: &Config<'_>) -> Result<Vec<ParsedFile>, Error> {
    let base = base_iri(config)?;
    listed_files(config.paths)?
        .into_iter()
        .filter_map(|path| ParsedFile::read(path, &base, config).transpose())
        .collect()
}

fn base_iri(config: &Config<'_>) -> Result<IriAbsoluteBuf, Error> {
    match config.base {
        Some(base) => Ok(base.to_owned()),
        None => working_directory_iri(),
    }
}

fn working_directory_iri() -> Result<IriAbsoluteBuf, Error> {
    let directory = env::current_dir().context(WorkingDirectorySnafu)?;
    absolute_iri(&format!("file://{}/", encoded(&directory)?))
}

fn listed_files(paths: &[&Path]) -> Result<Vec<PathBuf>, Error> {
    let listings = paths
        .iter()
        .copied()
        .map(entry_files)
        .collect::<Result<Vec<_>, _>>()?;
    let mut files: Vec<PathBuf> = listings.into_iter().flatten().collect();
    files.sort();
    files.dedup();
    Ok(files)
}

fn entry_files(entry: &Path) -> Result<Vec<PathBuf>, Error> {
    if !entry.is_dir() {
        return Ok(vec![entry.to_path_buf()]);
    }
    let configuration = entry.join("config.ttl");
    let files = directory_files(entry)?
        .into_iter()
        .filter(|path| *path != configuration)
        .collect();
    Ok(files)
}

fn directory_files(directory: &Path) -> Result<Vec<PathBuf>, Error> {
    let entries = fs::read_dir(directory)
        .context(ReadSnafu { path: directory })?
        .map(|entry| entry.context(ReadSnafu { path: directory }))
        .collect::<Result<Vec<_>, _>>()?;
    let nested = entries
        .into_iter()
        .filter(|entry| !entry.file_name().to_string_lossy().starts_with('.'))
        .map(|entry| descend(entry.path()))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(nested.into_iter().flatten().collect())
}

fn descend(path: PathBuf) -> Result<Vec<PathBuf>, Error> {
    if path.is_dir() {
        directory_files(&path)
    } else {
        Ok(vec![path])
    }
}

fn resolve_key_links(parsed: Vec<ParsedFile>, keys: &Keys) -> Vec<File> {
    parsed.into_iter().map(|file| file.resolve(keys)).collect()
}

impl Graph for RdfRepository {
    fn triples(&self) -> impl Iterator<Item = &impl TriplePositions> {
        self.located().map(|located| located.triple)
    }

    fn contains(&self, triple: impl TriplePositions) -> bool {
        self.located()
            .any(|located| located.triple.eq_triple(&triple))
    }

    fn len(&self) -> usize {
        self.located().count()
    }
}

impl GraphLocations for RdfRepository {
    type Location<'a> = Location<'a>;

    fn locations(&self, triple: impl TriplePositions) -> impl Iterator<Item = Location<'_>> {
        self.located()
            .filter(move |located| located.triple.eq_triple(&triple))
            .map(|located| located.location)
    }
}

impl ParsedFile {
    fn read(path: PathBuf, base: &IriAbsolute, config: &Config<'_>) -> Result<Option<Self>, Error> {
        let Some(syntax) = Syntax::from_path(&path) else {
            return Ok(None);
        };
        let document = document_iri(&path, base)?;
        let text = fs::read_to_string(&path).context(ReadSnafu { path: &path })?;
        let content =
            Content::parse(syntax, &text, &document, config).context(ParseSnafu { path: &path })?;
        Ok(Some(ParsedFile {
            path,
            document,
            content,
        }))
    }

    pub fn file_name_key(&self) -> Option<KeyBuf> {
        KeyBuf::new(self.path.file_stem()?.to_str()?).ok()
    }

    pub fn resource(&self) -> IriBuf {
        self.document.clone().into()
    }

    fn resolve(self, keys: &Keys) -> File {
        let key_links = self
            .content
            .pending_links()
            .flat_map(|link| link.resolve(keys))
            .collect();
        File {
            path: self.path,
            content: self.content,
            key_links,
        }
    }
}

impl File {
    fn key_links<'a>(&'a self, keys: &'a Keys) -> impl Iterator<Item = KeyLink<'a>> {
        self.content
            .pending_links()
            .map(|link| KeyLink::new(&self.path, link.key(), keys.resources(link.key())))
    }

    fn located(&self) -> impl Iterator<Item = Located<'_>> {
        self.content
            .spanned()
            .chain(self.key_links.iter().map(Wikilink::spanned))
            .map(|spanned| Located {
                location: Location {
                    path: &self.path,
                    span: spanned.span.clone(),
                },
                triple: spanned.triple,
            })
    }
}

impl<'a> KeyLink<'a> {
    fn new(path: &'a Path, key: &'a Key, resources: &'a [IriBuf]) -> Self {
        if resources.is_empty() {
            KeyLink::Unresolved { path, key }
        } else {
            KeyLink::Resolved {
                path,
                key,
                resources,
            }
        }
    }
}

impl Syntax {
    fn from_path(path: &Path) -> Option<Self> {
        match path.extension().and_then(OsStr::to_str) {
            Some("md") => Some(Syntax::Markdown),
            Some("ttl") => Some(Syntax::Turtle),
            _ => None,
        }
    }
}

fn document_iri(path: &Path, base: &IriAbsolute) -> Result<IriAbsoluteBuf, Error> {
    let reference = encoded(path)?;
    if path.is_absolute() {
        return absolute_iri(&format!("file://{reference}"));
    }
    let relative = IriRelative::new(&reference).context(ResolveSnafu {
        reference: &reference,
    })?;
    absolute_iri(&relative.resolve(base))
}

fn absolute_iri(iri: &str) -> Result<IriAbsoluteBuf, Error> {
    IriAbsoluteBuf::new(iri).context(ResolveSnafu { reference: iri })
}

fn encoded(path: &Path) -> Result<String, Error> {
    let text = path.to_str().context(Utf8PathSnafu { path })?;
    Ok(text.chars().map(encoded_character).collect())
}

fn encoded_character(character: char) -> String {
    let allowed = character.is_ascii_alphanumeric()
        || !character.is_ascii()
        || "-._~!$&'()*+,;=:@/".contains(character);
    if allowed {
        character.to_string()
    } else {
        format!("%{:02X}", character as u32)
    }
}

impl Content {
    fn parse(
        syntax: Syntax,
        text: &str,
        document: &IriAbsolute,
        config: &Config<'_>,
    ) -> Result<Self, ParseError> {
        match syntax {
            Syntax::Markdown => MarkdownFile::parse(text, document, config).map(Content::Markdown),
            Syntax::Turtle => TurtleBlock::parse(text, document, 0).map(Content::Turtle),
        }
    }

    fn spanned(&self) -> Box<dyn Iterator<Item = Spanned<'_>> + '_> {
        match self {
            Content::Markdown(file) => Box::new(file.spanned()),
            Content::Turtle(block) => Box::new(block.spanned()),
        }
    }

    fn pending_links(&self) -> Box<dyn Iterator<Item = &PendingLink> + '_> {
        match self {
            Content::Markdown(file) => Box::new(file.pending_links()),
            Content::Turtle(_) => Box::new(iter::empty()),
        }
    }
}
