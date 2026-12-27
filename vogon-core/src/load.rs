//! Loading a workspace: source files → YAML → raw types → model.

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use serde::Deserialize;
use serde_saphyr::{Error as YamlError, Location, MessageFormatter, Spanned, UserMessageFormatter};

use crate::diagnostic::{Code, Diagnostic, Level, LintLevel, Lints};
use crate::model::{
    Activity, ActivityLevel, BackwardLink, Common, Dependency, Description, Element, Format,
    Guidance, GuidanceType, Id, Kind, Manifest, OverrideFields, Position, Process, Reference,
    Responsibilities, ResponsibilityModel, Role, Status, Structure, TailoringOperation, Target,
    Task, WorkProduct, Workspace,
};
use crate::raw::{
    KindOnly, RawActivity, RawActivityLevel, RawBackwardLink, RawDescription, RawFormat,
    RawGuidance, RawGuidanceType, RawLintLevel, RawManifest, RawOverrideFields, RawPosition,
    RawProcess, RawResponsibilities, RawResponsibilityModel, RawRole, RawStatus,
    RawTailoringOperation, RawTask, RawWorkProduct, Ref, VersionOnly,
};
use crate::source::{SourceFile, SourceId, Sources, Span};
use crate::validate;

/// File name of the manifest.
pub const MANIFEST: &str = "vogon.yaml";

/// Format version read by this version of Vogon.
pub const FORMAT_VERSION: u64 = 1;

/// Result of loading a workspace.
#[derive(Debug)]
pub struct Loaded {
    /// Every file read, for rendering diagnostics.
    pub sources: Sources,
    /// Problems found, sorted by location.
    pub diagnostics: Vec<Diagnostic>,
    /// The workspace, when no error was found.
    pub workspace: Option<Workspace>,
    /// Lint configuration of the manifest, when it could be read.
    pub lints: Lints,
}

/// A file or directory of the workspace could not be read.
#[derive(Debug)]
pub struct LoadError {
    path: PathBuf,
    source: io::Error,
}

impl LoadError {
    fn new(path: &Path, source: io::Error) -> Self {
        Self {
            path: path.to_owned(),
            source,
        }
    }

    /// Path that could not be read.
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "cannot read `{}`: {}", self.path.display(), self.source)
    }
}

impl std::error::Error for LoadError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.source)
    }
}

/// Loads the workspace of the manifest file `manifest`, usually
/// `<root>/`[`MANIFEST`]. Source patterns are relative to its directory.
///
/// Problems in the workspace are reported as diagnostics; only I/O failures
/// other than a missing file are returned as errors.
pub fn load(manifest: &Path) -> Result<Loaded, LoadError> {
    let mut loader = Loader {
        sources: Sources::default(),
        diagnostics: Vec::new(),
        lints: Lints::default(),
        display_root: directory_of(manifest).to_owned(),
        loaded: BTreeMap::new(),
        stack: Vec::new(),
    };
    let name = manifest
        .file_name()
        .map_or_else(|| manifest.to_string_lossy(), |name| name.to_string_lossy())
        .into_owned();
    let workspace = loader.workspace(manifest, name)?;
    let Loader {
        sources,
        mut diagnostics,
        lints,
        ..
    } = loader;
    diagnostics.sort_by_key(|d| (d.label().map(|l| (l.span.source, l.span.offset)), d.code()));
    let workspace = workspace.filter(|_| diagnostics.iter().all(|d| d.level() != Level::Error));
    Ok(Loaded {
        sources,
        diagnostics,
        workspace,
        lints,
    })
}

/// Directory of a manifest file. `Path::parent` is empty for a bare file name.
fn directory_of(manifest: &Path) -> &Path {
    match manifest.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    }
}

/// Dependencies of a workspace by alias; `None` when the dependency could not
/// be loaded (the problem is already reported).
type LoadedDependencies = BTreeMap<Id, Option<Arc<Workspace>>>;

struct Loader {
    sources: Sources,
    diagnostics: Vec<Diagnostic>,
    lints: Lints,
    /// Directory of the manifest given to [`load`]: file names in
    /// diagnostics are relative to it, including files of dependencies.
    display_root: PathBuf,
    /// Dependencies already loaded, by canonical manifest path; `None` when
    /// invalid.
    loaded: BTreeMap<PathBuf, Option<Arc<Workspace>>>,
    /// Workspaces being loaded, outermost first: canonical manifest path and
    /// workspace name.
    stack: Vec<(PathBuf, String)>,
}

impl Loader {
    /// Loads the workspace of a manifest, `name` being the manifest as shown
    /// in diagnostics, and its dependencies first.
    fn workspace(
        &mut self,
        manifest_path: &Path,
        name: String,
    ) -> Result<Option<Workspace>, LoadError> {
        let root = directory_of(manifest_path);
        tracing::info!("loading the workspace of `{}`", manifest_path.display());
        let Some(manifest) = self.load_manifest(manifest_path, root, name)? else {
            return Ok(None);
        };
        if self.stack.is_empty() {
            self.lints = manifest.lints.clone();
        }
        let canonical =
            fs::canonicalize(manifest_path).map_err(|e| LoadError::new(manifest_path, e))?;
        self.stack.push((canonical, manifest.name.clone()));
        let workspace = self.workspace_content(manifest_path, root, manifest);
        self.stack.pop();
        workspace
    }

    fn workspace_content(
        &mut self,
        manifest_path: &Path,
        root: &Path,
        manifest: Manifest,
    ) -> Result<Option<Workspace>, LoadError> {
        let mut dependencies = LoadedDependencies::new();
        for dependency in &manifest.dependencies {
            let loaded = self.dependency(root, dependency)?;
            dependencies.insert(dependency.alias.clone(), loaded);
        }
        let mut elements = Vec::new();
        let mut complete = true;
        let files = discover(root, &self.display_root, manifest_path, &manifest.sources)?;
        tracing::info!("{} element files matched by the sources", files.len());
        for (name, path) in files {
            tracing::debug!("loading `{name}`");
            match self.load_element(name, path)? {
                Some(element) => elements.push(element),
                None => complete = false,
            }
        }
        if !complete {
            // References to elements that failed to load would only produce
            // misleading diagnostics.
            tracing::debug!("references not resolved: some element files did not load");
            return Ok(None);
        }
        let errors = self.error_count();
        let elements = Resolver {
            manifest: &manifest,
            dependencies: &dependencies,
            sources: &self.sources,
            diagnostics: &mut self.diagnostics,
        }
        .resolve(elements);
        let mut workspace = Workspace {
            root: root.to_owned(),
            manifest,
            elements,
            dependencies: dependencies
                .into_iter()
                .filter_map(|(alias, workspace)| Some((alias, workspace?)))
                .collect(),
            processes: BTreeMap::new(),
        };
        if self.error_count() == errors {
            // The semantic rules assume that every reference resolves.
            workspace.processes =
                validate::validate(&workspace, &self.sources, &mut self.diagnostics);
        }
        Ok(Some(workspace))
    }

    fn error_count(&self) -> usize {
        self.diagnostics
            .iter()
            .filter(|d| d.level() == Level::Error)
            .count()
    }

    /// Loads a dependency of the workspace in `root`, once per workspace.
    /// Only its errors are reported: its warnings are the business of its
    /// own authors.
    fn dependency(
        &mut self,
        root: &Path,
        dependency: &Dependency,
    ) -> Result<Option<Arc<Workspace>>, LoadError> {
        let alias = &dependency.alias;
        let path = root.join(&dependency.path).join(MANIFEST);
        let name = display_name(&self.display_root, &path);
        if !path.is_file() {
            self.diagnostics.push(
                Diagnostic::new(
                    Code::E0001,
                    format!("manifest `{name}` of dependency `{alias}` not found"),
                )
                .with_label(
                    dependency.span,
                    format!("no `{MANIFEST}` in this directory"),
                )
                .with_help("fix the path, relative to the directory of the manifest"),
            );
            return Ok(None);
        }
        let canonical = fs::canonicalize(&path).map_err(|e| LoadError::new(&path, e))?;
        if let Some(start) = self.stack.iter().position(|(p, _)| *p == canonical) {
            let names: Vec<&str> = self.stack[start..]
                .iter()
                .map(|(_, n)| n.as_str())
                .collect();
            let message = match names.as_slice() {
                [only] => format!("`{only}` depends on itself"),
                [first, rest @ ..] => {
                    let mut message = format!("`{first}`");
                    for name in rest {
                        message.push_str(&format!(" depends on `{name}`, which"));
                    }
                    message.push_str(&format!(" depends on `{first}`"));
                    message
                }
                [] => unreachable!("the stack holds the workspace being loaded"),
            };
            self.diagnostics.push(
                Diagnostic::new(Code::E0106, format!("cycle in dependencies: {message}"))
                    .with_label(dependency.span, format!("leads back to `{}`", names[0]))
                    .with_help("a workspace cannot depend on itself, even through other workspaces; remove one of the dependencies of the cycle"),
            );
            return Ok(None);
        }
        if let Some(loaded) = self.loaded.get(&canonical) {
            return Ok(loaded.clone());
        }
        tracing::debug!("loading dependency `{alias}`");
        let start = self.diagnostics.len();
        let workspace = self.workspace(&path, name)?;
        let errors: Vec<Diagnostic> = self
            .diagnostics
            .split_off(start)
            .into_iter()
            .filter(|d| d.level() == Level::Error)
            .collect();
        let workspace = workspace.filter(|_| errors.is_empty()).map(Arc::new);
        self.diagnostics.extend(errors);
        self.loaded.insert(canonical, workspace.clone());
        Ok(workspace)
    }

    fn read(&mut self, path: &Path, name: &str, code: Code) -> Result<Option<SourceId>, LoadError> {
        match fs::read_to_string(path) {
            Ok(text) => Ok(Some(self.sources.add(
                name.to_owned(),
                path.to_owned(),
                text,
            ))),
            Err(e) if e.kind() == io::ErrorKind::InvalidData => {
                self.diagnostics.push(Diagnostic::new(
                    code,
                    format!("`{name}` is not valid UTF-8"),
                ));
                Ok(None)
            }
            Err(e) => Err(LoadError::new(path, e)),
        }
    }

    fn load_manifest(
        &mut self,
        path: &Path,
        root: &Path,
        name: String,
    ) -> Result<Option<Manifest>, LoadError> {
        if !path.is_file() {
            self.diagnostics.push(
                Diagnostic::new(Code::E0001, format!("manifest `{name}` not found"))
                    .with_help("run `vogon init` to create a workspace"),
            );
            return Ok(None);
        }
        let Some(source) = self.read(path, &name, Code::E0001)? else {
            return Ok(None);
        };
        let file = self.sources.get(source);
        // The version is read first: a manifest of another format version
        // may have other fields, which would only produce misleading errors.
        let version = match parse::<VersionOnly>(file.text()) {
            Ok(VersionOnly {
                vogon: Some(version),
            }) => Some(version),
            _ => None,
        };
        let raw = match version {
            Some(ref version) if version.value != FORMAT_VERSION => None,
            _ => match parse::<RawManifest>(file.text()) {
                Ok(raw) => Some(raw),
                Err(e) => {
                    let diagnostic = yaml_diagnostic(file, source, &e, Code::E0001, Code::E0001);
                    self.diagnostics.push(diagnostic);
                    return Ok(None);
                }
            },
        };
        let version = raw.as_ref().map_or(version, |raw| Some(raw.vogon.clone()));
        if let Some(version) = version.filter(|v| v.value != FORMAT_VERSION) {
            let span = span_of(file, source, &version.referenced);
            self.diagnostics.push(
                Diagnostic::new(
                    Code::E0002,
                    format!("unsupported format version `{}`", version.value),
                )
                .with_label(
                    span,
                    format!("this version of Vogon reads format {FORMAT_VERSION}"),
                )
                .with_help("upgrade Vogon, or fix the version"),
            );
            return Ok(None);
        }
        let Some(raw) = raw else {
            return Ok(None);
        };
        let mut cx = Converter {
            file,
            source,
            dir: root,
            diagnostics: &mut self.diagnostics,
        };
        Ok(cx.manifest(raw))
    }

    fn load_element(&mut self, name: String, path: PathBuf) -> Result<Option<Element>, LoadError> {
        let Some(source) = self.read(&path, &name, Code::E0003)? else {
            return Ok(None);
        };
        let file = self.sources.get(source);
        let dir = path.parent().unwrap_or(Path::new(""));
        let kind = match parse::<KindOnly>(file.text()) {
            Ok(k) => k.kind,
            Err(e) => {
                let diagnostic = if file.text().lines().all(is_blank_line) {
                    Diagnostic::new(Code::E0004, format!("`{name}` is empty"))
                        .with_help("an element file holds exactly one element")
                } else {
                    yaml_diagnostic(file, source, &e, Code::E0003, Code::E0004)
                };
                self.diagnostics.push(diagnostic);
                return Ok(None);
            }
        };
        let mut cx = Converter {
            file,
            source,
            dir,
            diagnostics: &mut self.diagnostics,
        };
        Ok(cx.element(&kind))
    }
}

fn is_blank_line(line: &str) -> bool {
    let line = line.trim();
    line.is_empty() || line.starts_with('#') || line == "---" || line == "..."
}

/// Files matched by the source patterns, sorted by name, without duplicates
/// and without the manifest. Names are relative to `display_root`.
fn discover(
    root: &Path,
    display_root: &Path,
    manifest: &Path,
    patterns: &[String],
) -> Result<Vec<(String, PathBuf)>, LoadError> {
    let invalid_root = || {
        LoadError::new(
            root,
            io::Error::new(io::ErrorKind::InvalidData, "the path is not valid UTF-8"),
        )
    };
    let escaped_root = glob::Pattern::escape(root.to_str().ok_or_else(invalid_root)?);
    let manifest = fs::canonicalize(manifest).map_err(|e| LoadError::new(manifest, e))?;
    let options = glob::MatchOptions {
        case_sensitive: true,
        require_literal_separator: true,
        require_literal_leading_dot: false,
    };
    let mut files = BTreeMap::new();
    for pattern in patterns {
        let full = format!("{escaped_root}/{pattern}");
        // Patterns are validated with the manifest, and the root is escaped.
        let paths = glob::glob_with(&full, options).map_err(|e| {
            LoadError::new(root, io::Error::new(io::ErrorKind::InvalidInput, e.msg))
        })?;
        for path in paths {
            let path = path.map_err(|e| LoadError::new(root, io::Error::other(e.to_string())))?;
            if !path.is_file() {
                continue;
            }
            let canonical = fs::canonicalize(&path).map_err(|e| LoadError::new(&path, e))?;
            if canonical == manifest {
                continue;
            }
            files
                .entry(canonical)
                .or_insert_with(|| (display_name(display_root, &path), path));
        }
    }
    let mut files: Vec<_> = files.into_values().collect();
    files.sort();
    Ok(files)
}

/// Path relative to the root when possible, with `/` separators, and without
/// the `dir/..` pairs that paths of dependencies accumulate.
fn display_name(root: &Path, path: &Path) -> String {
    let relative = path.strip_prefix(root).unwrap_or(path);
    let mut parts: Vec<String> = Vec::new();
    for component in relative.components() {
        match component {
            Component::CurDir => {}
            Component::Normal(part) => parts.push(part.to_string_lossy().into_owned()),
            Component::ParentDir => {
                if parts.last().is_some_and(|last| last != "..") {
                    parts.pop();
                } else {
                    parts.push("..".to_owned());
                }
            }
            Component::RootDir | Component::Prefix(_) => {
                return path.to_string_lossy().replace('\\', "/");
            }
        }
    }
    parts.join("/")
}

fn parse<'de, T: Deserialize<'de>>(text: &'de str) -> Result<T, YamlError> {
    let mut options = serde_saphyr::Options::default();
    options.merge_keys = serde_saphyr::MergeKeyPolicy::Error;
    options.with_snippet = false;
    serde_saphyr::from_str_with_options(text, options)
}

/// Converts a YAML error. Errors about the shape of the data (unknown field,
/// wrong type...) get `shape`, other errors get `syntax`.
fn yaml_diagnostic(
    file: &SourceFile,
    source: SourceId,
    error: &YamlError,
    syntax: Code,
    shape: Code,
) -> Diagnostic {
    let original = error.original_error();
    let is_shape = matches!(
        original,
        YamlError::Message { .. }
            | YamlError::Unexpected { .. }
            | YamlError::NullIntoString { .. }
            | YamlError::InvalidScalar { .. }
            | YamlError::InvalidBooleanStrict { .. }
            | YamlError::SerdeInvalidType { .. }
            | YamlError::SerdeInvalidValue { .. }
            | YamlError::SerdeInvalidLength { .. }
            | YamlError::SerdeUnknownVariant { .. }
            | YamlError::SerdeUnknownField { .. }
            | YamlError::SerdeMissingField { .. }
            | YamlError::UnexpectedValueForUnit { .. }
            | YamlError::UnexpectedValueForUnitEnumVariant { .. }
    );
    let code = if is_shape { shape } else { syntax };
    let message = UserMessageFormatter.format_message(original).into_owned();
    let diagnostic = Diagnostic::new(code, message);
    match error.location() {
        Some(location) if location.line() > 0 => {
            diagnostic.with_label(span_of(file, source, &location), "")
        }
        _ => diagnostic,
    }
}

/// Byte span of a location. Locations of parser errors carry no byte offset:
/// it is computed from the line and column.
fn span_of(file: &SourceFile, source: SourceId, location: &Location) -> Span {
    let span = location.span();
    if let (Some(offset), Some(len)) = (span.byte_offset(), span.byte_len()) {
        return Span {
            source,
            offset: offset as usize,
            len: len as usize,
        };
    }
    let offset = file.offset_of(location.line() as usize, location.column() as usize);
    let len = file.text()[offset..]
        .chars()
        .next()
        .filter(|c| *c != '\n')
        .map_or(0, char::len_utf8);
    Span {
        source,
        offset,
        len,
    }
}

/// Converts raw types of one file into the model, reporting E0004, E0005 and
/// E0006. Conversions return `None` when the value is invalid; they keep
/// going to report every problem of the file.
struct Converter<'a> {
    file: &'a SourceFile,
    source: SourceId,
    dir: &'a Path,
    diagnostics: &'a mut Vec<Diagnostic>,
}

const ID_HELP: &str = "ids use lowercase letters, digits and `-`";

impl Converter<'_> {
    fn span(&self, location: &Location) -> Span {
        span_of(self.file, self.source, location)
    }

    fn error(&mut self, code: Code, message: String, location: &Location, label: &str) {
        let span = self.span(location);
        self.diagnostics
            .push(Diagnostic::new(code, message).with_label(span, label));
    }

    // -- Manifest ----------------------------------------------------------

    fn manifest(&mut self, raw: RawManifest) -> Option<Manifest> {
        let mut valid = true;
        for pattern in &raw.sources {
            if let Err(e) = glob::Pattern::new(&pattern.value) {
                self.error(
                    Code::E0001,
                    format!("invalid glob pattern `{}`", pattern.value),
                    &pattern.referenced,
                    e.msg,
                );
                valid = false;
            }
        }
        let mut dependencies = Vec::new();
        for (alias, dependency) in raw.dependencies.0 {
            match Id::new(&alias.value) {
                Some(id) => dependencies.push(Dependency {
                    alias: id,
                    path: PathBuf::from(&dependency.path.value),
                    span: self.span(&dependency.path.referenced),
                }),
                None => {
                    self.error(
                        Code::E0001,
                        format!("invalid dependency alias `{}`", alias.value),
                        &alias.referenced,
                        ID_HELP,
                    );
                    valid = false;
                }
            }
        }
        let mut lints = Lints::default();
        for (code, level) in raw.lints.0 {
            let level = match level {
                RawLintLevel::Allow => LintLevel::Allow,
                RawLintLevel::Warn => LintLevel::Warn,
                RawLintLevel::Deny => LintLevel::Deny,
            };
            match code.value.parse::<Code>() {
                Ok(parsed) if lints.set(parsed, level) => {}
                Ok(parsed) => {
                    let span = self.span(&code.referenced);
                    self.diagnostics.push(
                        Diagnostic::new(
                            Code::E0001,
                            format!("`{parsed}` is an error and cannot be configured"),
                        )
                        .with_label(span, "not a warning")
                        .with_help("only warnings (`W` codes) can be configured"),
                    );
                    valid = false;
                }
                Err(()) => {
                    self.error(
                        Code::E0001,
                        format!("unknown diagnostic code `{}`", code.value),
                        &code.referenced,
                        "unknown code",
                    );
                    valid = false;
                }
            }
        }
        valid.then(|| Manifest {
            name: raw.name,
            responsibility_model: match raw.responsibility_model {
                RawResponsibilityModel::Rasic => ResponsibilityModel::Rasic,
                RawResponsibilityModel::Raci => ResponsibilityModel::Raci,
            },
            sources: raw.sources.into_iter().map(|p| p.value).collect(),
            dependencies,
            lints,
            format: raw.build.format.map(|format| match format {
                RawFormat::Markdown => Format::Markdown,
            }),
        })
    }

    // -- Elements ----------------------------------------------------------

    fn element(&mut self, kind: &Spanned<String>) -> Option<Element> {
        let text = self.file.text();
        let parsed = match kind.value.as_str() {
            "role" => parse::<RawRole>(text).map(|r| self.role(r)),
            "work_product" => parse::<RawWorkProduct>(text).map(|r| self.work_product(r)),
            "guidance" => parse::<RawGuidance>(text).map(|r| self.guidance(r)),
            "task" => parse::<RawTask>(text).map(|r| self.task(r)),
            "activity" => parse::<RawActivity>(text).map(|r| self.activity(r)),
            "process" => parse::<RawProcess>(text).map(|r| self.process(r)),
            other => {
                let kinds: Vec<_> = Kind::ALL.iter().map(|k| format!("`{k}`")).collect();
                let span = self.span(&kind.referenced);
                self.diagnostics.push(
                    Diagnostic::new(Code::E0004, format!("unknown element kind `{other}`"))
                        .with_label(span, "unknown kind")
                        .with_help(format!("expected one of {}", kinds.join(", "))),
                );
                return None;
            }
        };
        match parsed {
            Ok(element) => element,
            Err(e) => {
                let diagnostic =
                    yaml_diagnostic(self.file, self.source, &e, Code::E0003, Code::E0004);
                self.diagnostics.push(diagnostic);
                None
            }
        }
    }

    fn common(
        &mut self,
        id: Spanned<String>,
        name: String,
        status: RawStatus,
        description: RawDescription,
        tags: Vec<String>,
    ) -> Option<Common> {
        let span = self.span(&id.referenced);
        let parsed = Id::new(&id.value);
        if parsed.is_none() {
            self.diagnostics.push(
                Diagnostic::new(Code::E0006, format!("invalid id `{}`", id.value))
                    .with_label(span, ID_HELP)
                    .with_help("rename the element, for example `design-review`"),
            );
        }
        let description = self.description(description);
        Some(Common {
            id: parsed?,
            span,
            name,
            status: status_of(status),
            description,
            tags,
        })
    }

    /// Reads the description file. A missing file is reported and replaced
    /// by an empty text: it does not prevent checking references.
    fn description(&mut self, raw: RawDescription) -> Description {
        match raw {
            RawDescription::Inline(text) => Description::Inline(text),
            RawDescription::File(file) => {
                let path = self.dir.join(&file.value);
                match fs::read_to_string(&path) {
                    Ok(content) => Description::File { path, content },
                    Err(e) => {
                        let message = if e.kind() == io::ErrorKind::NotFound {
                            format!("description file `{}` not found", file.value)
                        } else {
                            format!("cannot read description file `{}`: {e}", file.value)
                        };
                        self.error(
                            Code::E0005,
                            message,
                            &file.referenced,
                            "path relative to the element file",
                        );
                        Description::Inline(String::new())
                    }
                }
            }
        }
    }

    fn reference(&mut self, raw: &Ref) -> Option<Reference> {
        let span = self.span(&raw.referenced);
        let target = match raw.value.split_once(':') {
            None => Id::new(&raw.value).map(Target::Local),
            Some((alias, id)) => Id::new(alias)
                .zip(Id::new(id))
                .map(|(alias, id)| Target::External { alias, id }),
        };
        if target.is_none() {
            self.diagnostics.push(
                Diagnostic::new(Code::E0006, format!("invalid reference `{}`", raw.value))
                    .with_label(span, ID_HELP)
                    .with_help("write `id`, or `alias:id` for an element of a dependency"),
            );
        }
        Some(Reference {
            target: target?,
            span,
        })
    }

    fn references(&mut self, raw: &[Ref]) -> Option<Vec<Reference>> {
        let all: Vec<_> = raw.iter().map(|r| self.reference(r)).collect();
        all.into_iter().collect()
    }

    /// A reference that builds the tree of a process (`contains`, `add`,
    /// `with`): it designates an element of this workspace. The structure
    /// is owned by the parents, so an element of a dependency is reused
    /// through `extends` only.
    fn local_reference(&mut self, raw: &Ref) -> Option<Reference> {
        if raw.value.contains(':') {
            let span = self.span(&raw.referenced);
            self.diagnostics.push(
                Diagnostic::new(Code::E0006, format!("invalid reference `{}`", raw.value))
                    .with_label(span, "an element of this workspace, without alias")
                    .with_help(
                        "the tree of a process is built from elements of its own workspace; reuse the tree of a dependency with `extends`",
                    ),
            );
            return None;
        }
        self.reference(raw)
    }

    fn local_references(&mut self, raw: &[Ref]) -> Option<Vec<Reference>> {
        let all: Vec<_> = raw.iter().map(|r| self.local_reference(r)).collect();
        all.into_iter().collect()
    }

    fn links(&mut self, raw: Vec<RawBackwardLink>) -> Option<Vec<BackwardLink>> {
        let all: Vec<_> = raw
            .into_iter()
            .map(|link| {
                Some(BackwardLink {
                    to: self.reference(&link.to)?,
                    condition: link.condition,
                })
            })
            .collect();
        all.into_iter().collect()
    }

    fn responsibilities(&mut self, raw: RawResponsibilities) -> Option<Responsibilities> {
        let responsible = self.references(&raw.responsible);
        let accountable = self.reference(&raw.accountable);
        let support = self.references(&raw.support);
        let consulted = self.references(&raw.consulted);
        let informed = self.references(&raw.informed);
        Some(Responsibilities {
            responsible: responsible?,
            accountable: accountable?,
            support: support?,
            consulted: consulted?,
            informed: informed?,
        })
    }

    fn role(&mut self, raw: RawRole) -> Option<Element> {
        let common = self.common(raw.id, raw.name, raw.status, raw.description, raw.tags);
        Some(Element::Role(Role { common: common? }))
    }

    fn work_product(&mut self, raw: RawWorkProduct) -> Option<Element> {
        let common = self.common(raw.id, raw.name, raw.status, raw.description, raw.tags);
        let owner = self.reference(&raw.owner);
        let guidance = self.references(&raw.guidance);
        Some(Element::WorkProduct(WorkProduct {
            common: common?,
            owner: owner?,
            guidance: guidance?,
        }))
    }

    fn guidance(&mut self, raw: RawGuidance) -> Option<Element> {
        let common = self.common(raw.id, raw.name, raw.status, raw.description, raw.tags);
        Some(Element::Guidance(Guidance {
            common: common?,
            guidance_type: match raw.guidance_type {
                RawGuidanceType::Template => GuidanceType::Template,
                RawGuidanceType::Checklist => GuidanceType::Checklist,
                RawGuidanceType::Example => GuidanceType::Example,
                RawGuidanceType::Guideline => GuidanceType::Guideline,
            },
        }))
    }

    fn task(&mut self, raw: RawTask) -> Option<Element> {
        let common = self.common(raw.id, raw.name, raw.status, raw.description, raw.tags);
        let inputs = self.references(&raw.inputs);
        let outputs = self.references(&raw.outputs);
        let after = self.references(&raw.after);
        let feedback = self.links(raw.feedback);
        let rework = self.links(raw.rework);
        let responsibilities = self.responsibilities(raw.responsibilities);
        let guidance = self.references(&raw.guidance);
        Some(Element::Task(Task {
            common: common?,
            inputs: inputs?,
            outputs: outputs?,
            entry_criteria: raw.entry_criteria,
            exit_criteria: raw.exit_criteria,
            after: after?,
            feedback: feedback?,
            rework: rework?,
            responsibilities: responsibilities?,
            guidance: guidance?,
        }))
    }

    fn activity(&mut self, raw: RawActivity) -> Option<Element> {
        let common = self.common(raw.id, raw.name, raw.status, raw.description, raw.tags);
        let contains = self.local_references(&raw.contains);
        let after = self.references(&raw.after);
        Some(Element::Activity(Activity {
            common: common?,
            level: level_of(raw.level),
            contains: contains?,
            after: after?,
        }))
    }

    fn process(&mut self, raw: RawProcess) -> Option<Element> {
        let id_location = raw.id.referenced;
        let common = self.common(raw.id, raw.name, raw.status, raw.description, raw.tags);
        let owner = self.reference(&raw.owner);
        let structure = match (raw.contains, raw.extends, raw.tailoring) {
            (Some(contains), None, None) => self
                .local_references(&contains.value)
                .map(Structure::Contains),
            (None, Some(base), Some(tailoring)) => {
                let base = self.reference(&base);
                let operations: Vec<_> = tailoring
                    .value
                    .into_iter()
                    .map(|op| self.tailoring_operation(op))
                    .collect();
                let operations: Option<Vec<_>> = operations.into_iter().collect();
                Some(Structure::Extends {
                    base: base?,
                    tailoring: operations?,
                })
            }
            (Some(_), Some(base), _) => {
                self.shape_error(
                    "a process cannot both contain its tree and extend another process",
                    &base.referenced,
                    "remove `extends` and `tailoring`, or `contains`",
                );
                None
            }
            (Some(_), None, Some(tailoring)) => {
                self.shape_error(
                    "`tailoring` requires `extends`",
                    &tailoring.referenced,
                    "a process that contains its tree has nothing to tailor",
                );
                None
            }
            (None, Some(base), None) => {
                self.shape_error(
                    "`extends` requires `tailoring`",
                    &base.referenced,
                    "write `tailoring: []` to inherit the base process unchanged",
                );
                None
            }
            (None, None, Some(tailoring)) => {
                self.shape_error(
                    "`tailoring` requires `extends`",
                    &tailoring.referenced,
                    "add the base process with `extends`",
                );
                None
            }
            (None, None, None) => {
                self.shape_error(
                    "a process needs either `contains` or `extends`",
                    &id_location,
                    "list the children of the process in `contains`, or tailor another process with `extends` and `tailoring`",
                );
                None
            }
        };
        Some(Element::Process(Process {
            common: common?,
            owner: owner?,
            structure: structure?,
        }))
    }

    fn shape_error(&mut self, message: &str, location: &Location, help: &str) {
        let span = self.span(location);
        self.diagnostics.push(
            Diagnostic::new(Code::E0004, message)
                .with_label(span, "")
                .with_help(help),
        );
    }

    fn tailoring_operation(
        &mut self,
        raw: Spanned<RawTailoringOperation>,
    ) -> Option<TailoringOperation> {
        let op = raw.value;
        let keys: Vec<(&str, &Ref)> = [
            ("add", op.add.as_ref()),
            ("remove", op.remove.as_ref()),
            ("replace", op.replace.as_ref()),
            ("override", op.override_.as_ref()),
        ]
        .into_iter()
        .filter_map(|(name, value)| value.map(|v| (name, v)))
        .collect();
        let (name, target) = match keys.as_slice() {
            [single] => *single,
            [] => {
                self.shape_error(
                    "a tailoring operation needs one of `add`, `remove`, `replace` or `override`",
                    &raw.referenced,
                    "write one operation per list item",
                );
                return None;
            }
            [_, (second, value), ..] => {
                let location = value.referenced;
                self.shape_error(
                    &format!("a tailoring operation cannot also be a `{second}` operation"),
                    &location,
                    "write one operation per list item",
                );
                return None;
            }
        };
        let target = target.clone();
        // Fields each operation requires; the others are forbidden.
        let companions: &[&str] = match name {
            "add" => &["to", "position"],
            "replace" => &["with"],
            "override" => &["set"],
            _ => &[],
        };
        let article = if matches!(name, "add" | "override") {
            "an"
        } else {
            "a"
        };
        let present: [(&str, Option<Location>); 4] = [
            ("to", op.to.as_ref().map(|v| v.referenced)),
            ("position", op.position.as_ref().map(|v| v.referenced)),
            ("with", op.with.as_ref().map(|v| v.referenced)),
            ("set", op.set.as_ref().map(|v| v.referenced)),
        ];
        let mut valid = true;
        for (field, location) in present {
            match (companions.contains(&field), location) {
                (false, Some(location)) => {
                    self.shape_error(
                        &format!("`{field}` is not allowed in {article} `{name}` operation"),
                        &location,
                        &format!("remove `{field}`"),
                    );
                    valid = false;
                }
                (true, None) => {
                    self.shape_error(
                        &format!("missing `{field}` in {article} `{name}` operation"),
                        &target.referenced,
                        &format!("add `{field}` to this operation"),
                    );
                    valid = false;
                }
                _ => {}
            }
        }
        let target = if name == "add" {
            self.local_reference(&target)
        } else {
            self.reference(&target)
        };
        if !valid {
            return None;
        }
        match (name, op.to, op.position, op.with, op.set) {
            ("add", Some(to), Some(position), None, None) => {
                let to = self.reference(&to);
                let position = self.position(position.value);
                Some(TailoringOperation::Add {
                    element: target?,
                    to: to?,
                    position: position?,
                })
            }
            ("remove", None, None, None, None) => {
                Some(TailoringOperation::Remove { target: target? })
            }
            ("replace", None, None, Some(with), None) => {
                let with = self.local_reference(&with);
                Some(TailoringOperation::Replace {
                    target: target?,
                    with: with?,
                })
            }
            ("override", None, None, None, Some(set)) => {
                let set = self.override_fields(set.value);
                Some(TailoringOperation::Override {
                    target: target?,
                    set: Box::new(set?),
                })
            }
            _ => unreachable!("operation fields are checked above"),
        }
    }

    fn position(&mut self, raw: RawPosition) -> Option<Position> {
        Some(match raw {
            RawPosition::First => Position::First,
            RawPosition::Last => Position::Last,
            RawPosition::Before(r) => Position::Before(self.reference(&r)?),
            RawPosition::Following(r) => Position::Following(self.reference(&r)?),
        })
    }

    fn optional_references(&mut self, raw: Option<Vec<Ref>>) -> Option<Option<Vec<Reference>>> {
        match raw {
            Some(r) => self.references(&r).map(Some),
            None => Some(None),
        }
    }

    fn optional_links(
        &mut self,
        raw: Option<Vec<RawBackwardLink>>,
    ) -> Option<Option<Vec<BackwardLink>>> {
        match raw {
            Some(r) => self.links(r).map(Some),
            None => Some(None),
        }
    }

    fn override_fields(&mut self, raw: RawOverrideFields) -> Option<OverrideFields> {
        let inputs = self.optional_references(raw.inputs);
        let outputs = self.optional_references(raw.outputs);
        let after = self.optional_references(raw.after);
        let feedback = self.optional_links(raw.feedback);
        let rework = self.optional_links(raw.rework);
        let responsibilities = match raw.responsibilities {
            Some(r) => self.responsibilities(r).map(Some),
            None => Some(None),
        };
        let guidance = self.optional_references(raw.guidance);
        let no_contains = match raw.contains {
            Some(contains) => {
                self.shape_error(
                    "`contains` cannot be overridden",
                    &contains.referenced,
                    "change the children of an inherited activity with `add`, `remove` and `replace`",
                );
                None
            }
            None => Some(()),
        };
        let description = raw.description.map(|d| self.description(d));
        no_contains?;
        Some(OverrideFields {
            name: raw.name,
            status: raw.status.map(status_of),
            description,
            tags: raw.tags,
            inputs: inputs?,
            outputs: outputs?,
            entry_criteria: raw.entry_criteria,
            exit_criteria: raw.exit_criteria,
            after: after?,
            feedback: feedback?,
            rework: rework?,
            responsibilities: responsibilities?,
            guidance: guidance?,
            level: raw.level.map(level_of),
        })
    }
}

fn status_of(raw: RawStatus) -> Status {
    match raw {
        RawStatus::Draft => Status::Draft,
        RawStatus::Review => Status::Review,
        RawStatus::Approved => Status::Approved,
        RawStatus::Deprecated => Status::Deprecated,
    }
}

fn level_of(raw: RawActivityLevel) -> ActivityLevel {
    match raw {
        RawActivityLevel::Phase => ActivityLevel::Phase,
        RawActivityLevel::Activity => ActivityLevel::Activity,
    }
}

// ---------------------------------------------------------------------------
// Resolution

/// What a reference must designate.
#[derive(Clone, Copy)]
pub(crate) struct Expect {
    /// Kinds the designated element may have.
    pub(crate) kinds: &'static [Kind],
    /// The reference designates an element of the base process, which a
    /// tailoring operation changes or uses as a landmark (`remove`, `to`,
    /// `position`...). The tailored process does not depend on it.
    pub(crate) inherited: bool,
}

impl Expect {
    const fn new(kinds: &'static [Kind]) -> Self {
        Self {
            kinds,
            inherited: false,
        }
    }

    const fn inherited(kinds: &'static [Kind]) -> Self {
        Self {
            kinds,
            inherited: true,
        }
    }
}

const ROLE: Expect = Expect::new(&[Kind::Role]);
const WORK_PRODUCT: Expect = Expect::new(&[Kind::WorkProduct]);
const GUIDANCE: Expect = Expect::new(&[Kind::Guidance]);
const TASK: Expect = Expect::new(&[Kind::Task]);
const NODE: Expect = Expect::new(&[Kind::Task, Kind::Activity]);
const PROCESS: Expect = Expect::new(&[Kind::Process]);
const INHERITED_NODE: Expect = Expect::inherited(&[Kind::Task, Kind::Activity]);
const INHERITED_ACTIVITY: Expect = Expect::inherited(&[Kind::Activity]);

/// Calls `f` on every reference of an element, with what it must designate.
pub(crate) fn visit_references(element: &Element, f: &mut impl FnMut(&Reference, Expect)) {
    match element {
        Element::Role(_) | Element::Guidance(_) => {}
        Element::WorkProduct(e) => {
            f(&e.owner, ROLE);
            all(&e.guidance, GUIDANCE, f);
        }
        Element::Task(e) => {
            all(&e.inputs, WORK_PRODUCT, f);
            all(&e.outputs, WORK_PRODUCT, f);
            all(&e.after, NODE, f);
            links(&e.feedback, f);
            links(&e.rework, f);
            responsibilities(&e.responsibilities, f);
            all(&e.guidance, GUIDANCE, f);
        }
        Element::Activity(e) => {
            all(&e.contains, NODE, f);
            all(&e.after, NODE, f);
        }
        Element::Process(e) => {
            f(&e.owner, ROLE);
            match &e.structure {
                Structure::Contains(children) => all(children, NODE, f),
                Structure::Extends { base, tailoring } => {
                    f(base, PROCESS);
                    for op in tailoring {
                        tailoring_references(op, f);
                    }
                }
            }
        }
    }
}

fn all(refs: &[Reference], expect: Expect, f: &mut impl FnMut(&Reference, Expect)) {
    refs.iter().for_each(|r| f(r, expect));
}

fn links(links: &[BackwardLink], f: &mut impl FnMut(&Reference, Expect)) {
    links.iter().for_each(|l| f(&l.to, TASK));
}

fn responsibilities(r: &Responsibilities, f: &mut impl FnMut(&Reference, Expect)) {
    all(&r.responsible, ROLE, f);
    f(&r.accountable, ROLE);
    all(&r.support, ROLE, f);
    all(&r.consulted, ROLE, f);
    all(&r.informed, ROLE, f);
}

fn tailoring_references(op: &TailoringOperation, f: &mut impl FnMut(&Reference, Expect)) {
    match op {
        TailoringOperation::Add {
            element,
            to,
            position,
        } => {
            f(element, NODE);
            f(to, INHERITED_ACTIVITY);
            if let Position::Before(r) | Position::Following(r) = position {
                f(r, INHERITED_NODE);
            }
        }
        TailoringOperation::Remove { target } => f(target, INHERITED_NODE),
        TailoringOperation::Replace { target, with } => {
            f(target, INHERITED_NODE);
            f(with, NODE);
        }
        TailoringOperation::Override { target, set } => {
            f(target, INHERITED_NODE);
            let lists = [
                (&set.inputs, WORK_PRODUCT),
                (&set.outputs, WORK_PRODUCT),
                (&set.after, NODE),
                (&set.guidance, GUIDANCE),
            ];
            for (list, expect) in lists {
                all(list.as_deref().unwrap_or_default(), expect, f);
            }
            for set_links in [&set.feedback, &set.rework].into_iter().flatten() {
                links(set_links, f);
            }
            if let Some(r) = &set.responsibilities {
                responsibilities(r, f);
            }
        }
    }
}

/// Reports E0101 to E0105 on parsed elements.
struct Resolver<'a> {
    manifest: &'a Manifest,
    dependencies: &'a LoadedDependencies,
    sources: &'a Sources,
    diagnostics: &'a mut Vec<Diagnostic>,
}

impl Resolver<'_> {
    fn resolve(mut self, parsed: Vec<Element>) -> BTreeMap<Id, Element> {
        let mut elements: BTreeMap<Id, Element> = BTreeMap::new();
        for element in parsed {
            if let Some(first) = elements.get(element.id()) {
                let common = element.common();
                self.diagnostics.push(
                    Diagnostic::new(Code::E0102, format!("duplicate id `{}`", common.id))
                        .with_label(common.span, "already used by another element")
                        .with_help(format!(
                            "`{}` is first defined at {}; ids are unique in a workspace",
                            common.id,
                            self.sources.position(first.common().span)
                        )),
                );
                continue;
            }
            elements.insert(element.id().clone(), element);
        }

        let mut found = Vec::new();
        for element in elements.values() {
            visit_references(element, &mut |reference, expect| {
                found.extend(self.check(&elements, reference, expect));
            });
        }
        self.diagnostics.extend(found);

        self.check_parents(&elements);
        elements
    }

    fn check(
        &self,
        elements: &BTreeMap<Id, Element>,
        reference: &Reference,
        expect: Expect,
    ) -> Option<Diagnostic> {
        let (target, place) = match &reference.target {
            Target::Local(id) => (elements.get(id), "this workspace".to_owned()),
            Target::External { alias, id } => {
                let known = self.manifest.dependencies.iter().any(|d| &d.alias == alias);
                if !known {
                    return Some(
                        Diagnostic::new(Code::E0105, format!("unknown dependency alias `{alias}`"))
                            .with_label(reference.span, "not declared in the manifest")
                            .with_help(format!(
                                "declare `{alias}` under `dependencies` in `{MANIFEST}`, or fix the reference"
                            )),
                    );
                }
                // A dependency that failed to load is already reported.
                let dependency = self.dependencies.get(alias)?.as_ref()?;
                (dependency.elements.get(id), format!("dependency `{alias}`"))
            }
        };
        let written = &reference.target;
        let expected = kinds_text(expect.kinds);
        match target {
            None => {
                let id = match written {
                    Target::Local(id) | Target::External { id, .. } => id,
                };
                Some(
                    Diagnostic::new(Code::E0101, format!("unresolved reference `{written}`"))
                        .with_label(reference.span, format!("no element `{id}` in {place}"))
                        .with_help(format!(
                            "declare {expected} with this id, or fix the reference"
                        )),
                )
            }
            Some(target) if !expect.kinds.contains(&target.kind()) => Some(
                Diagnostic::new(
                    Code::E0103,
                    format!(
                        "`{written}` is {}, expected {expected}",
                        kinds_text(&[target.kind()])
                    ),
                )
                .with_label(reference.span, format!("expected {expected}"))
                .with_help(format!(
                    "`{written}` is defined at {}",
                    self.sources.position(target.common().span)
                )),
            ),
            Some(_) => None,
        }
    }

    /// E0104: every task and activity has at most one parent.
    fn check_parents(&mut self, elements: &BTreeMap<Id, Element>) {
        let mut parents: BTreeMap<&Id, &Id> = BTreeMap::new();
        for element in elements.values() {
            let children = match element {
                Element::Activity(a) => &a.contains,
                Element::Process(Process {
                    structure: Structure::Contains(children),
                    ..
                }) => children,
                _ => continue,
            };
            for child in children {
                let Target::Local(id) = &child.target else {
                    continue;
                };
                let is_node = elements
                    .get(id)
                    .is_some_and(|e| matches!(e.kind(), Kind::Task | Kind::Activity));
                if !is_node {
                    continue;
                }
                let parent = element.id();
                match parents.get(id) {
                    None => {
                        parents.insert(id, parent);
                    }
                    Some(first) => {
                        let (message, label) = if *first == parent {
                            (
                                format!("`{id}` is listed twice in `{parent}`"),
                                "listed again",
                            )
                        } else {
                            (
                                format!("`{id}` is contained by both `{first}` and `{parent}`"),
                                "second parent",
                            )
                        };
                        self.diagnostics.push(
                            Diagnostic::new(Code::E0104, message)
                                .with_label(child.span, label)
                                .with_help("a task or an activity belongs to exactly one parent; remove one of the entries"),
                        );
                    }
                }
            }
        }
    }
}

/// `a role`, `a task or an activity`.
fn kinds_text(kinds: &[Kind]) -> String {
    let names: Vec<_> = kinds
        .iter()
        .map(|k| {
            let name = k.as_str().replace('_', " ");
            let article = if name.starts_with(['a', 'e', 'i', 'o', 'u']) {
                "an"
            } else {
                "a"
            };
            format!("{article} {name}")
        })
        .collect();
    names.join(" or ")
}
