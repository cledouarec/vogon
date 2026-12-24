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

mod flow;
mod markdown;
mod matrix;
mod pages;

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::model::{Element, Kind, Workspace};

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

/// Generates the documentation of a valid workspace.
pub fn generate(workspace: &Workspace) -> Documentation {
    let site = pages::Site::new(workspace);
    let mut pages = BTreeMap::new();
    pages.insert("index.md".to_owned(), site.index());
    for (id, element) in &workspace.elements {
        let content = match element {
            Element::Role(role) => site.role(role),
            Element::WorkProduct(product) => site.work_product(product),
            Element::Guidance(guidance) => site.guidance(guidance),
            Element::Task(task) => site.task(task),
            Element::Activity(activity) => site.activity(activity),
            Element::Process(process) => site.process(process),
        };
        pages.insert(format!("{}/{id}.md", directory(element.kind())), content);
    }
    Documentation { pages }
}
