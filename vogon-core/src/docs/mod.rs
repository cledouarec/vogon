//! Markdown documentation of a workspace.
//!
//! One page per element of the workspace, in a directory per kind, and an
//! index. Pages link to each other with relative links. Elements of the
//! dependencies have no page: a reference to one of them gives its name and
//! its qualified id. Processes are documented resolved: the page of a
//! tailored process shows its final tree, and details the elements that
//! have no page of their own or whose fields differ in this process.
//!
//! The output is deterministic: elements are sorted by id, children keep the
//! order of `contains`, and nothing depends on the time or the platform.
//!
//! [`pages`] computes what each page shows; Tera templates embedded in the
//! crate (`templates/markdown`) write it.

mod flow;
mod markdown;
mod matrix;
mod pages;

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::Serialize;
use tera::{Context, Kwargs, State, Tera};

use crate::model::{Element, Format, Kind, Workspace};

/// Templates of the Markdown pages, by name.
const TEMPLATES: [(&str, &str); 8] = [
    (
        "components.md",
        include_str!("templates/markdown/components.md"),
    ),
    ("index.md", include_str!("templates/markdown/index.md")),
    ("role.md", include_str!("templates/markdown/role.md")),
    (
        "work_product.md",
        include_str!("templates/markdown/work_product.md"),
    ),
    (
        "guidance.md",
        include_str!("templates/markdown/guidance.md"),
    ),
    ("task.md", include_str!("templates/markdown/task.md")),
    (
        "activity.md",
        include_str!("templates/markdown/activity.md"),
    ),
    ("process.md", include_str!("templates/markdown/process.md")),
];

/// The documentation could not be generated: a template is invalid or
/// does not match the data of the pages. This is a bug of Vogon.
#[derive(Debug)]
pub struct GenerateError(tera::Error);

impl fmt::Display for GenerateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "cannot render the documentation: {}", self.0)
    }
}

impl std::error::Error for GenerateError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.0)
    }
}

impl From<tera::Error> for GenerateError {
    fn from(e: tera::Error) -> Self {
        Self(e)
    }
}

/// The generated pages, by path relative to the output directory, with `/`
/// as separator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Documentation {
    pages: BTreeMap<String, String>,
}

impl Documentation {
    /// Every page, sorted by path: relative path and Markdown content.
    pub fn pages(&self) -> impl Iterator<Item = (&str, &str)> {
        self.pages.iter().map(|(p, c)| (p.as_str(), c.as_str()))
    }

    /// Content of the page at `path`, if any.
    pub fn page(&self, path: &str) -> Option<&str> {
        self.pages.get(path).map(String::as_str)
    }

    /// Writes every page under `dir`, creating directories as needed and
    /// replacing existing pages. Files that are not generated are left
    /// untouched. Returns the path of the file that could not be written
    /// with the error.
    pub fn write(&self, dir: &Path) -> Result<(), (PathBuf, io::Error)> {
        for (relative, content) in &self.pages {
            let path = relative.split('/').fold(dir.to_owned(), |p, c| p.join(c));
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).map_err(|e| (parent.to_owned(), e))?;
            }
            fs::write(&path, content).map_err(|e| (path.clone(), e))?;
        }
        Ok(())
    }
}

/// Directory of the pages of a kind.
fn directory(kind: Kind) -> &'static str {
    match kind {
        Kind::Role => "roles",
        Kind::WorkProduct => "work-products",
        Kind::Guidance => "guidance",
        Kind::Task => "tasks",
        Kind::Activity => "activities",
        Kind::Process => "processes",
    }
}

/// The template engine with the Markdown templates and their `md` filter,
/// which escapes text written by users.
fn engine() -> Result<Tera, GenerateError> {
    let mut tera = Tera::new();
    tera.autoescape_on(Vec::<&str>::new());
    tera.register_filter("md", |text: &str, _: Kwargs, _: &State| {
        markdown::escape(text)
    });
    tera.add_raw_templates(TEMPLATES)?;
    Ok(tera)
}

fn render(tera: &Tera, template: &str, page: &impl Serialize) -> Result<String, GenerateError> {
    let context = Context::from_serialize(page)?;
    Ok(tera.render(template, &context)?)
}

/// Generates the documentation of a valid workspace in `format`.
pub fn generate(workspace: &Workspace, format: Format) -> Result<Documentation, GenerateError> {
    tracing::info!("generating the {format} documentation");
    let tera = match format {
        Format::Markdown => engine()?,
    };
    let site = pages::Site::new(workspace);
    let mut pages = BTreeMap::new();
    pages.insert(
        "index.md".to_owned(),
        render(&tera, "index.md", &site.index())?,
    );
    for (id, element) in &workspace.elements {
        let content = match element {
            Element::Role(role) => render(&tera, "role.md", &site.role(role)),
            Element::WorkProduct(product) => {
                render(&tera, "work_product.md", &site.work_product(product))
            }
            Element::Guidance(guidance) => render(&tera, "guidance.md", &site.guidance(guidance)),
            Element::Task(task) => render(&tera, "task.md", &site.task(task)),
            Element::Activity(activity) => render(&tera, "activity.md", &site.activity(activity)),
            Element::Process(process) => render(&tera, "process.md", &site.process(process)),
        }?;
        pages.insert(format!("{}/{id}.md", directory(element.kind())), content);
    }
    Ok(Documentation { pages })
}
