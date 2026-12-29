use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};

use clap::{Args, Parser, ValueEnum};
use oxrdfio::{RdfFormat, RdfSerializer};
use rdf_repository_export::{Config, Graph, JsonLdContext, KeyLink, RdfRepository};
use rdf_trilith_iri::{IriAbsoluteBuf, IriBuf};
use rdf_trilith_statement::to_oxrdf;
use snafu::{OptionExt, ResultExt, Snafu};

#[derive(Parser)]
#[command(name = "rdf-r-export", version, about)]
struct Arguments {
    #[arg(
        required = true,
        value_name = "PATH",
        help = "Files and directories that hold the repository"
    )]
    paths: Vec<PathBuf>,
    #[arg(
        long,
        value_name = "IRI",
        help = "IRI that relative file paths resolve against; the working directory without it"
    )]
    base: Option<IriAbsoluteBuf>,
    #[arg(
        long,
        value_name = "IRI",
        help = "Predicate of the triple that a link in a markdown body yields; no such triple without it"
    )]
    link_predicate: Option<IriBuf>,
    #[arg(
        long,
        value_name = "IRI",
        help = "Predicate of the triple that holds a markdown body"
    )]
    body_predicate: IriBuf,
    #[arg(
        long,
        value_name = "FILE",
        help = "JSON file with the JSON-LD context that maps the frontmatter keys"
    )]
    context: PathBuf,
    #[command(flatten)]
    output: Output,
}

#[derive(Args)]
#[group(required = true)]
struct Output {
    #[arg(
        short = 'o',
        long = "output",
        value_name = "PATH",
        help = "File the triples are written to; stdout without it"
    )]
    path: Option<PathBuf>,
    #[arg(
        short,
        long,
        value_enum,
        help = "Serialization of the triples; inferred from the extension of the output file without it"
    )]
    serialization: Option<Serialization>,
}

#[derive(Clone, Copy, ValueEnum)]
enum Serialization {
    Turtle,
    NTriples,
}

#[derive(Debug, Snafu)]
enum Error {
    #[snafu(display("cannot infer the serialization from the output file, pass --serialization"))]
    UninferredSerialization,
    #[snafu(display("cannot read the context {}", path.display()))]
    ReadContext { path: PathBuf, source: io::Error },
    #[snafu(display("the context {} is not JSON", path.display()))]
    ParseContext {
        path: PathBuf,
        source: serde_json::Error,
    },
    #[snafu(display("the context {} is not a JSON-LD context", path.display()))]
    InvalidContext {
        path: PathBuf,
        #[snafu(source(from(rdf_repository_export::Error, Box::new)))]
        source: Box<rdf_repository_export::Error>,
    },
    #[snafu(display("cannot construct the repository"))]
    Repository {
        #[snafu(source(from(rdf_repository_export::Error, Box::new)))]
        source: Box<rdf_repository_export::Error>,
    },
    #[snafu(display("cannot create the output file {}", path.display()))]
    CreateOutput { path: PathBuf, source: io::Error },
    #[snafu(display("cannot write the triples"))]
    Write { source: io::Error },
}

#[snafu::report]
fn main() -> Result<(), Error> {
    let arguments = Arguments::parse();
    let serialization = arguments.output.serialization()?;
    let context = read_context(&arguments.context)?;
    let paths: Vec<&Path> = arguments.paths.iter().map(PathBuf::as_path).collect();
    let repository = RdfRepository::construct(&Config {
        paths: &paths,
        base: arguments.base.as_deref(),
        link_predicate: arguments.link_predicate.as_deref(),
        body_predicate: &arguments.body_predicate,
        context: &context,
    })
    .context(RepositorySnafu)?;
    warn_about_unresolved_keys(&repository);
    write_triples(
        &repository,
        serialization.into(),
        arguments.output.writer()?,
    )
}

fn warn_about_unresolved_keys(repository: &RdfRepository) {
    repository.key_links().for_each(|link| {
        if let KeyLink::Unresolved { path, key } = link {
            eprintln!(
                "warning: link key {key} in {} names no resource",
                path.display()
            );
        }
    });
}

impl Output {
    fn serialization(&self) -> Result<Serialization, Error> {
        self.serialization
            .or_else(|| self.inferred_serialization())
            .context(UninferredSerializationSnafu)
    }

    fn inferred_serialization(&self) -> Option<Serialization> {
        let extension = self.path.as_ref()?.extension()?.to_str()?;
        Serialization::from_extension(extension)
    }

    fn writer(&self) -> Result<Box<dyn Write>, Error> {
        let Some(path) = &self.path else {
            return Ok(Box::new(BufWriter::new(io::stdout().lock())));
        };
        let file = File::create(path).context(CreateOutputSnafu { path })?;
        Ok(Box::new(BufWriter::new(file)))
    }
}

impl Serialization {
    fn from_extension(extension: &str) -> Option<Self> {
        match extension {
            "ttl" => Some(Serialization::Turtle),
            "nt" => Some(Serialization::NTriples),
            _ => None,
        }
    }
}

fn read_context(path: &Path) -> Result<JsonLdContext, Error> {
    let text = fs::read_to_string(path).context(ReadContextSnafu { path })?;
    let terms = serde_json::from_str(&text).context(ParseContextSnafu { path })?;
    JsonLdContext::new(terms).context(InvalidContextSnafu { path })
}

fn write_triples(graph: &impl Graph, format: RdfFormat, writer: impl Write) -> Result<(), Error> {
    let mut serializer = RdfSerializer::from_format(format).for_writer(writer);
    graph
        .triples()
        .try_for_each(|triple| serializer.serialize_triple(&to_oxrdf(triple)))
        .context(WriteSnafu)?;
    serializer
        .finish()
        .and_then(|mut writer| writer.flush())
        .context(WriteSnafu)
}

impl From<Serialization> for RdfFormat {
    fn from(serialization: Serialization) -> Self {
        match serialization {
            Serialization::Turtle => RdfFormat::Turtle,
            Serialization::NTriples => RdfFormat::NTriples,
        }
    }
}
