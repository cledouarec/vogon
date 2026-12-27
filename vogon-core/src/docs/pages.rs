//! Content of each page, as the data rendered by the templates.
//!
//! This module decides what each page shows and where every link leads;
//! the templates in `templates/markdown` decide how it is written.

use std::collections::BTreeMap;

use serde::Serialize;

use super::directory;
use super::flow;
use super::markdown::{block, one_line, shift_headings};
use super::matrix;
use crate::model::{
    Activity, ActivityLevel, BackwardLink, Common, Description, Element, Guidance, GuidanceType,
    Id, Kind, Process, Reference, ResponsibilityModel, Role, Status, Structure, Target, Task,
    WorkProduct, Workspace,
};
use crate::resolved::{self, QualifiedId};

/// Pages of a kind are one directory below the output directory.
const UP: &str = "../";

/// The process whose tree an element is shown in, if any: its id and its
/// resolved tree.
type Scope<'a> = Option<(&'a Id, &'a resolved::Process)>;

/// A reference to an element. Rendered as a link to `href` when there is
/// one, followed by the qualified id in code when there is one; an element
/// that cannot be found is only its id in code.
#[derive(Debug, Serialize)]
pub(super) struct Link {
    name: Option<String>,
    href: Option<String>,
    code: Option<String>,
}

/// Title and fields shared by every element.
#[derive(Debug, Serialize)]
pub(super) struct Header {
    name: String,
    kind: &'static str,
    id: String,
    status: &'static str,
    tags: Vec<String>,
}

#[derive(Debug, Serialize)]
pub(super) struct Section {
    title: &'static str,
    items: Vec<Link>,
}

#[derive(Debug, Serialize)]
pub(super) struct Index {
    name: String,
    sections: Vec<Section>,
}

#[derive(Debug, Serialize)]
pub(super) struct Letter {
    name: &'static str,
    tasks: Vec<Link>,
}

#[derive(Debug, Serialize)]
pub(super) struct RoleInProcess {
    process: Link,
    letters: Vec<Letter>,
}

#[derive(Debug, Serialize)]
pub(super) struct RolePage {
    header: Header,
    description: String,
    owns: Vec<Link>,
    processes: Vec<RoleInProcess>,
}

#[derive(Debug, Serialize)]
pub(super) struct ProductInProcess {
    process: Link,
    producers: Vec<Link>,
    consumers: Vec<Link>,
}

#[derive(Debug, Serialize)]
pub(super) struct WorkProductPage {
    header: Header,
    owner: Link,
    description: String,
    guidance: Vec<Link>,
    processes: Vec<ProductInProcess>,
}

/// An element using a guidance: a work product, or the tasks of a process.
#[derive(Debug, Serialize)]
pub(super) struct GuidanceUser {
    element: Link,
    tasks: Vec<Link>,
}

#[derive(Debug, Serialize)]
pub(super) struct GuidancePage {
    header: Header,
    guidance_type: &'static str,
    description: String,
    users: Vec<GuidanceUser>,
}

/// Where a task or an activity of the workspace is used.
#[derive(Debug, Serialize)]
pub(super) struct Placement {
    contained_by: Vec<Link>,
    processes: Vec<Link>,
}

#[derive(Debug, Serialize)]
pub(super) struct BackwardLinkView {
    to: Link,
    condition: String,
}

/// Sections of a task, under headings of the `heading` level (`##`).
#[derive(Debug, Serialize)]
pub(super) struct TaskBody {
    heading: String,
    description: String,
    inputs: Vec<Link>,
    outputs: Vec<Link>,
    entry_criteria: Vec<String>,
    exit_criteria: Vec<String>,
    after: Vec<Link>,
    feedback: Vec<BackwardLinkView>,
    rework: Vec<BackwardLinkView>,
    responsible: Vec<Link>,
    accountable: Link,
    /// The RACI model has no support letter.
    has_support: bool,
    support: Vec<Link>,
    consulted: Vec<Link>,
    informed: Vec<Link>,
    guidance: Vec<Link>,
}

/// Sections of an activity, under headings of the `heading` level (`##`).
#[derive(Debug, Serialize)]
pub(super) struct ActivityBody {
    heading: String,
    description: String,
    contains: Vec<Link>,
    after: Vec<Link>,
}

#[derive(Debug, Serialize)]
pub(super) struct TaskPage {
    header: Header,
    placement: Placement,
    body: TaskBody,
}

#[derive(Debug, Serialize)]
pub(super) struct ActivityPage {
    header: Header,
    level: &'static str,
    placement: Placement,
    body: ActivityBody,
}

#[derive(Debug, Serialize)]
pub(super) struct TreeItem {
    /// Two spaces per level below the process.
    indent: String,
    link: Link,
}

#[derive(Debug, Serialize)]
pub(super) struct Matrix {
    roles: Vec<Link>,
    rows: Vec<MatrixRow>,
    legend: &'static str,
}

#[derive(Debug, Serialize)]
pub(super) struct MatrixRow {
    task: Link,
    letters: Vec<&'static str>,
}

/// A task or an activity detailed in the page of a process.
#[derive(Debug, Serialize)]
pub(super) struct Detail {
    header: Header,
    level: Option<&'static str>,
    task: Option<TaskBody>,
    activity: Option<ActivityBody>,
}

/// The resolved process, when the workspace has one for the page.
#[derive(Debug, Serialize)]
pub(super) struct ProcessTree {
    tree: Vec<TreeItem>,
    flow: Option<String>,
    flow_legend: &'static str,
    matrix: Option<Matrix>,
    details: Vec<Detail>,
}

#[derive(Debug, Serialize)]
pub(super) struct ProcessPage {
    header: Header,
    owner: Link,
    extends: Option<Link>,
    description: String,
    resolved: Option<ProcessTree>,
}

pub(super) struct Site<'w> {
    workspace: &'w Workspace,
}

impl<'w> Site<'w> {
    pub(super) fn new(workspace: &'w Workspace) -> Self {
        Self { workspace }
    }

    fn model(&self) -> ResponsibilityModel {
        self.workspace.manifest.responsibility_model
    }

    /// The element designated by a qualified id of the workspace.
    fn element(&self, id: &QualifiedId) -> Option<&'w Element> {
        let mut workspace = self.workspace;
        for alias in id.aliases() {
            workspace = workspace.dependencies.get(alias)?;
        }
        workspace.elements.get(id.id())
    }

    /// A reference to an element from a page of a kind: a link to its page
    /// for an element of the workspace, its name and qualified id for an
    /// element of a dependency.
    fn link(&self, id: &QualifiedId) -> Link {
        match self.element(id) {
            Some(element) if id.is_local() => Link {
                name: Some(element.common().name.clone()),
                href: Some(format!("{UP}{}/{id}.md", directory(element.kind()))),
                code: None,
            },
            Some(element) => Link {
                name: Some(element.common().name.clone()),
                href: None,
                code: Some(id.to_string()),
            },
            None => Link {
                name: None,
                href: None,
                code: Some(id.to_string()),
            },
        }
    }

    fn links(&self, ids: &[QualifiedId]) -> Vec<Link> {
        ids.iter().map(|id| self.link(id)).collect()
    }

    /// A reference to a task or an activity of the tree of a process, from
    /// a page of a kind: its own page when it has one and the process does
    /// not change it, its details in the page of the process otherwise.
    fn node_link(&self, process: &Id, id: &QualifiedId, node: &resolved::Node) -> Link {
        let details = format!("{UP}processes/{process}.md#{id}");
        Link {
            name: Some(node.common().name.clone()),
            href: Some(node_target(id, node, &details)),
            code: None,
        }
    }

    /// A reference to a task or an activity from the body of an element: its
    /// place in the tree of the process `scope` when it is there, a plain
    /// reference otherwise.
    fn node_ref(&self, scope: Scope<'_>, id: &QualifiedId) -> Link {
        match scope.and_then(|(process, tree)| Some((process, tree.nodes.get(id)?))) {
            Some((process, node)) => self.node_link(process, id, node),
            None => self.link(id),
        }
    }

    fn node_refs(&self, scope: Scope<'_>, ids: &[QualifiedId]) -> Vec<Link> {
        ids.iter().map(|id| self.node_ref(scope, id)).collect()
    }

    /// Local processes whose tree holds `id`.
    fn processes_with(&self, id: &Id) -> Vec<QualifiedId> {
        let id = local(id);
        self.workspace
            .processes
            .iter()
            .filter(|(_, process)| process.nodes.contains_key(&id))
            .map(|(process, _)| local(process))
            .collect()
    }

    /// Activities and processes of the workspace listing `id` in their
    /// `contains`.
    fn parents_of(&self, id: &Id) -> Vec<QualifiedId> {
        let lists = |element: &'w Element| -> &'w [Reference] {
            match element {
                Element::Activity(activity) => &activity.contains,
                Element::Process(Process {
                    structure: Structure::Contains(children),
                    ..
                }) => children,
                _ => &[],
            }
        };
        self.workspace
            .elements
            .values()
            .filter(|element| {
                lists(element)
                    .iter()
                    .any(|r| r.target == Target::Local(id.clone()))
            })
            .map(|element| local(element.id()))
            .collect()
    }

    pub(super) fn index(&self) -> Index {
        let workspace = self.workspace;
        let sections = [
            ("Processes", Kind::Process),
            ("Activities", Kind::Activity),
            ("Tasks", Kind::Task),
            ("Roles", Kind::Role),
            ("Work products", Kind::WorkProduct),
            ("Guidance", Kind::Guidance),
        ];
        Index {
            name: workspace.manifest.name.clone(),
            sections: sections
                .into_iter()
                .map(|(title, kind)| Section {
                    title,
                    items: workspace
                        .elements
                        .values()
                        .filter(|element| element.kind() == kind)
                        .map(|element| Link {
                            name: Some(element.common().name.clone()),
                            href: Some(format!("{}/{}.md", directory(kind), element.id())),
                            code: None,
                        })
                        .collect(),
                })
                .collect(),
        }
    }

    pub(super) fn role(&self, role: &Role) -> RolePage {
        let me = local(&role.common.id);
        let owns = self
            .workspace
            .elements
            .values()
            .filter(|element| {
                let owner = match element {
                    Element::WorkProduct(product) => &product.owner,
                    Element::Process(process) => &process.owner,
                    _ => return false,
                };
                qualify(owner) == me
            })
            .map(|element| self.link(&local(element.id())))
            .collect();
        let mut processes = Vec::new();
        for (id, process) in &self.workspace.processes {
            let mut letters: BTreeMap<usize, Vec<Link>> = BTreeMap::new();
            for (task_id, task) in process.tasks() {
                let roles = &task.responsibilities;
                let holds = [
                    roles.responsible.contains(&me),
                    roles.accountable == me,
                    roles.support.contains(&me),
                    roles.consulted.contains(&me),
                    roles.informed.contains(&me),
                ];
                for (letter, _) in holds.iter().enumerate().filter(|(_, held)| **held) {
                    let node = &process.nodes[task_id];
                    letters
                        .entry(letter)
                        .or_default()
                        .push(self.node_link(id, task_id, node));
                }
            }
            if !letters.is_empty() {
                processes.push(RoleInProcess {
                    process: self.link(&local(id)),
                    letters: letters
                        .into_iter()
                        .map(|(letter, tasks)| Letter {
                            name: LETTERS[letter],
                            tasks,
                        })
                        .collect(),
                });
            }
        }
        RolePage {
            header: header("role", &role.common),
            description: description(2, &role.common.description),
            owns,
            processes,
        }
    }

    pub(super) fn work_product(&self, product: &WorkProduct) -> WorkProductPage {
        let me = local(&product.common.id);
        let mut processes = Vec::new();
        for (id, process) in &self.workspace.processes {
            let mut producers = Vec::new();
            let mut consumers = Vec::new();
            for (task_id, task) in process.tasks() {
                let node = &process.nodes[task_id];
                if task.outputs.contains(&me) {
                    producers.push(self.node_link(id, task_id, node));
                }
                if task.inputs.contains(&me) {
                    consumers.push(self.node_link(id, task_id, node));
                }
            }
            if !producers.is_empty() || !consumers.is_empty() {
                processes.push(ProductInProcess {
                    process: self.link(&local(id)),
                    producers,
                    consumers,
                });
            }
        }
        WorkProductPage {
            header: header("work product", &product.common),
            owner: self.link(&qualify(&product.owner)),
            description: description(2, &product.common.description),
            guidance: product
                .guidance
                .iter()
                .map(|g| self.link(&qualify(g)))
                .collect(),
            processes,
        }
    }

    pub(super) fn guidance(&self, guidance: &Guidance) -> GuidancePage {
        let me = local(&guidance.common.id);
        let mut users: Vec<GuidanceUser> = self
            .workspace
            .elements
            .values()
            .filter(|element| match element {
                Element::WorkProduct(product) => product.guidance.iter().any(|g| qualify(g) == me),
                _ => false,
            })
            .map(|element| GuidanceUser {
                element: self.link(&local(element.id())),
                tasks: Vec::new(),
            })
            .collect();
        for (id, process) in &self.workspace.processes {
            let tasks: Vec<Link> = process
                .tasks()
                .filter(|(_, task)| task.guidance.contains(&me))
                .map(|(task_id, _)| self.node_link(id, task_id, &process.nodes[task_id]))
                .collect();
            if !tasks.is_empty() {
                users.push(GuidanceUser {
                    element: self.link(&local(id)),
                    tasks,
                });
            }
        }
        GuidancePage {
            header: header("guidance", &guidance.common),
            guidance_type: guidance_type(guidance.guidance_type),
            description: description(2, &guidance.common.description),
            users,
        }
    }

    pub(super) fn task(&self, task: &Task) -> TaskPage {
        TaskPage {
            header: header("task", &task.common),
            placement: self.placement(&task.common.id),
            body: self.task_body(2, None, &task_view(task)),
        }
    }

    pub(super) fn activity(&self, activity: &Activity) -> ActivityPage {
        ActivityPage {
            header: header("activity", &activity.common),
            level: level(activity.level),
            placement: self.placement(&activity.common.id),
            body: self.activity_body(2, None, &activity_view(activity)),
        }
    }

    fn placement(&self, id: &Id) -> Placement {
        Placement {
            contained_by: self.links(&self.parents_of(id)),
            processes: self.links(&self.processes_with(id)),
        }
    }

    pub(super) fn process(&self, process: &Process) -> ProcessPage {
        let id = &process.common.id;
        let extends = match &process.structure {
            Structure::Extends { base, .. } => Some(self.link(&qualify(base))),
            Structure::Contains(_) => None,
        };
        ProcessPage {
            header: header("process", &process.common),
            owner: self.link(&qualify(&process.owner)),
            extends,
            description: description(2, &process.common.description),
            resolved: self
                .workspace
                .processes
                .get(id)
                .map(|resolved| self.process_tree(id, resolved)),
        }
    }

    fn process_tree(&self, id: &Id, resolved: &resolved::Process) -> ProcessTree {
        let walked = resolved.walk();
        let tree = walked
            .iter()
            .map(|(node_id, node, depth)| TreeItem {
                indent: "  ".repeat(*depth),
                link: tree_item(node_id, node),
            })
            .collect();
        let matrix = matrix::matrix(resolved).map(|matrix| Matrix {
            roles: matrix.roles.iter().map(|role| self.link(role)).collect(),
            rows: matrix
                .rows
                .into_iter()
                .map(|(task, letters)| MatrixRow {
                    task: self.node_link(id, task, &resolved.nodes[task]),
                    letters,
                })
                .collect(),
            legend: matrix::legend(self.model()),
        });
        let scope = Some((id, resolved));
        let details = walked
            .iter()
            .filter(|(node_id, node, _)| !has_page(node_id, node))
            .map(|(node_id, node, _)| {
                let common = node.common();
                let header = Header {
                    name: common.name.clone(),
                    kind: match node {
                        resolved::Node::Task(_) => "task",
                        resolved::Node::Activity(_) => "activity",
                    },
                    id: node_id.to_string(),
                    status: status(common.status),
                    tags: common.tags.clone(),
                };
                match node {
                    resolved::Node::Task(task) => Detail {
                        header,
                        level: None,
                        task: Some(self.task_body(4, scope, task)),
                        activity: None,
                    },
                    resolved::Node::Activity(activity) => Detail {
                        header,
                        level: Some(level(activity.level)),
                        task: None,
                        activity: Some(self.activity_body(4, scope, activity)),
                    },
                }
            })
            .collect();
        ProcessTree {
            tree,
            flow: flow::diagram(resolved),
            flow_legend: flow::LEGEND,
            matrix,
            details,
        }
    }

    fn task_body(&self, level: usize, scope: Scope<'_>, task: &resolved::Task) -> TaskBody {
        let backward = |links: &[resolved::BackwardLink]| {
            links
                .iter()
                .map(|link| BackwardLinkView {
                    to: self.node_ref(scope, &link.to),
                    condition: one_line(&link.condition),
                })
                .collect()
        };
        let roles = &task.responsibilities;
        TaskBody {
            heading: "#".repeat(level),
            description: description(level, &task.common.description),
            inputs: self.links(&task.inputs),
            outputs: self.links(&task.outputs),
            entry_criteria: task.entry_criteria.iter().map(|c| one_line(c)).collect(),
            exit_criteria: task.exit_criteria.iter().map(|c| one_line(c)).collect(),
            after: self.node_refs(scope, &task.after),
            feedback: backward(&task.feedback),
            rework: backward(&task.rework),
            responsible: self.links(&roles.responsible),
            accountable: self.link(&roles.accountable),
            has_support: self.model() == ResponsibilityModel::Rasic,
            support: self.links(&roles.support),
            consulted: self.links(&roles.consulted),
            informed: self.links(&roles.informed),
            guidance: self.links(&task.guidance),
        }
    }

    fn activity_body(
        &self,
        level: usize,
        scope: Scope<'_>,
        activity: &resolved::Activity,
    ) -> ActivityBody {
        ActivityBody {
            heading: "#".repeat(level),
            description: description(level, &activity.common.description),
            contains: self.node_refs(scope, &activity.children),
            after: self.node_refs(scope, &activity.after),
        }
    }
}

/// Letters of the responsibilities, in the order of the fields of
/// [`resolved::Responsibilities`].
const LETTERS: [&str; 5] = [
    "Responsible",
    "Accountable",
    "Support",
    "Consulted",
    "Informed",
];

fn header(kind: &'static str, common: &Common) -> Header {
    Header {
        name: common.name.clone(),
        kind,
        id: common.id.to_string(),
        status: status(common.status),
        tags: common.tags.clone(),
    }
}

/// Whether a node of the tree of a process is documented by its own page:
/// an element of the workspace that the process does not change.
fn has_page(id: &QualifiedId, node: &resolved::Node) -> bool {
    id.is_local() && !node.common().overridden
}

/// Target of a link to a node of the tree of a process: its own page, or
/// `details` when it has none.
fn node_target(id: &QualifiedId, node: &resolved::Node, details: &str) -> String {
    if !has_page(id, node) {
        return details.to_owned();
    }
    let kind = match node {
        resolved::Node::Task(_) => Kind::Task,
        resolved::Node::Activity(_) => Kind::Activity,
    };
    format!("{UP}{}/{id}.md", directory(kind))
}

/// An entry of the tree of a process: a link to the page of the element, or
/// to its details below, with the qualified id of an inherited element.
fn tree_item(id: &QualifiedId, node: &resolved::Node) -> Link {
    Link {
        name: Some(node.common().name.clone()),
        href: Some(node_target(id, node, &format!("#{id}"))),
        code: (!id.is_local()).then(|| id.to_string()),
    }
}

/// A description written by users, with its headings moved below the
/// heading of `level` that introduces it.
fn description(level: usize, description: &Description) -> String {
    let text = match description {
        Description::Inline(text) => text,
        Description::File { content, .. } => content,
    };
    shift_headings(&block(text), level)
}

fn local(id: &Id) -> QualifiedId {
    QualifiedId::new(Vec::new(), id.clone())
}

/// A reference written in the workspace, as a qualified id.
fn qualify(reference: &Reference) -> QualifiedId {
    match &reference.target {
        Target::Local(id) => local(id),
        Target::External { alias, id } => QualifiedId::new(vec![alias.clone()], id.clone()),
    }
}

fn qualify_all(references: &[Reference]) -> Vec<QualifiedId> {
    references.iter().map(qualify).collect()
}

fn common_view(common: &Common) -> resolved::Common {
    resolved::Common {
        name: common.name.clone(),
        status: common.status,
        description: common.description.clone(),
        tags: common.tags.clone(),
        overridden: false,
    }
}

/// A task of the workspace, as written.
fn task_view(task: &Task) -> resolved::Task {
    let backward = |links: &[BackwardLink]| {
        links
            .iter()
            .map(|link| resolved::BackwardLink {
                to: qualify(&link.to),
                condition: link.condition.clone(),
            })
            .collect()
    };
    let roles = &task.responsibilities;
    resolved::Task {
        common: common_view(&task.common),
        inputs: qualify_all(&task.inputs),
        outputs: qualify_all(&task.outputs),
        entry_criteria: task.entry_criteria.clone(),
        exit_criteria: task.exit_criteria.clone(),
        after: qualify_all(&task.after),
        feedback: backward(&task.feedback),
        rework: backward(&task.rework),
        responsibilities: resolved::Responsibilities {
            responsible: qualify_all(&roles.responsible),
            accountable: qualify(&roles.accountable),
            support: qualify_all(&roles.support),
            consulted: qualify_all(&roles.consulted),
            informed: qualify_all(&roles.informed),
        },
        guidance: qualify_all(&task.guidance),
    }
}

/// An activity of the workspace, as written.
fn activity_view(activity: &Activity) -> resolved::Activity {
    resolved::Activity {
        common: common_view(&activity.common),
        level: activity.level,
        children: qualify_all(&activity.contains),
        after: qualify_all(&activity.after),
    }
}

fn status(status: Status) -> &'static str {
    match status {
        Status::Draft => "draft",
        Status::Review => "review",
        Status::Approved => "approved",
        Status::Deprecated => "deprecated",
    }
}

fn guidance_type(guidance_type: GuidanceType) -> &'static str {
    match guidance_type {
        GuidanceType::Template => "template",
        GuidanceType::Checklist => "checklist",
        GuidanceType::Example => "example",
        GuidanceType::Guideline => "guideline",
    }
}

fn level(level: ActivityLevel) -> &'static str {
    match level {
        ActivityLevel::Phase => "phase",
        ActivityLevel::Activity => "activity",
    }
}
