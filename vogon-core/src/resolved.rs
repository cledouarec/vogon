//! Processes as they are performed: the tree of every process of a
//! workspace, tailoring applied.
//!
//! A tailored process mixes elements of several workspaces, and an `override`
//! operation changes fields of an inherited element in this process only. The
//! types of this module hold the result: every task and activity of the tree
//! with its fields as they apply in the process, and every reference as the
//! workspace of the process writes it ([`QualifiedId`]).

use std::collections::BTreeMap;
use std::fmt;

use crate::model::{ActivityLevel, Description, Id, Status};

/// An element of a workspace or of one of its dependencies, as written in
/// that workspace: `id`, `corp:id`, or `corp:base:id` for an element of a
/// dependency of `corp` that the workspace does not declare itself.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct QualifiedId {
    aliases: Vec<Id>,
    id: Id,
}

impl QualifiedId {
    pub(crate) fn new(aliases: Vec<Id>, id: Id) -> Self {
        Self { aliases, id }
    }

    /// Aliases leading to the workspace of the element, outermost first;
    /// empty for an element of the workspace itself.
    pub fn aliases(&self) -> &[Id] {
        &self.aliases
    }

    /// Identifier of the element in its own workspace.
    pub fn id(&self) -> &Id {
        &self.id
    }

    /// Whether the element belongs to the workspace itself.
    pub fn is_local(&self) -> bool {
        self.aliases.is_empty()
    }
}

impl fmt::Display for QualifiedId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for alias in &self.aliases {
            write!(f, "{alias}:")?;
        }
        write!(f, "{}", self.id)
    }
}

/// The tree of a process, tailoring applied.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Process {
    /// Children of the process, in display order.
    pub children: Vec<QualifiedId>,
    /// Every task and activity of the tree.
    pub nodes: BTreeMap<QualifiedId, Node>,
}

impl Process {
    /// Every task and activity of the tree, depth first, in display order,
    /// with its depth: 0 for a child of the process.
    pub fn walk(&self) -> Vec<(&QualifiedId, &Node, usize)> {
        let mut walked = Vec::new();
        let mut stack: Vec<(&QualifiedId, usize)> =
            self.children.iter().rev().map(|id| (id, 0)).collect();
        while let Some((id, depth)) = stack.pop() {
            let Some(node) = self.nodes.get(id) else {
                continue;
            };
            walked.push((id, node, depth));
            if let Node::Activity(activity) = node {
                stack.extend(activity.children.iter().rev().map(|id| (id, depth + 1)));
            }
        }
        walked
    }

    /// Every task of the tree, in display order.
    pub fn tasks(&self) -> impl Iterator<Item = (&QualifiedId, &Task)> {
        self.walk()
            .into_iter()
            .filter_map(|(id, node, _)| match node {
                Node::Task(task) => Some((id, task.as_ref())),
                Node::Activity(_) => None,
            })
    }
}

/// A task or an activity in the tree of a process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Node {
    /// A task.
    Task(Box<Task>),
    /// An activity.
    Activity(Activity),
}

impl Node {
    /// Fields shared by tasks and activities.
    pub fn common(&self) -> &Common {
        match self {
            Node::Task(task) => &task.common,
            Node::Activity(activity) => &activity.common,
        }
    }

    /// Sibling elements that must be done first.
    pub fn after(&self) -> &[QualifiedId] {
        match self {
            Node::Task(task) => &task.after,
            Node::Activity(activity) => &activity.after,
        }
    }
}

/// Fields shared by tasks and activities.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Common {
    /// Human-readable name.
    pub name: String,
    /// Lifecycle status.
    pub status: Status,
    /// Description.
    pub description: Description,
    /// Free tags.
    pub tags: Vec<String>,
    /// Whether an `override` operation changes fields of the element in
    /// this process: the element then differs from its own definition.
    pub overridden: bool,
}

/// A task, with its fields as they apply in the process.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Task {
    /// Shared fields.
    pub common: Common,
    /// Work products consumed.
    pub inputs: Vec<QualifiedId>,
    /// Work products produced.
    pub outputs: Vec<QualifiedId>,
    /// Conditions to start the task.
    pub entry_criteria: Vec<String>,
    /// Conditions to finish the task.
    pub exit_criteria: Vec<String>,
    /// Sibling elements that must be done first.
    pub after: Vec<QualifiedId>,
    /// Information flowing back to upstream tasks.
    pub feedback: Vec<BackwardLink>,
    /// Upstream tasks to perform again.
    pub rework: Vec<BackwardLink>,
    /// Roles involved.
    pub responsibilities: Responsibilities,
    /// Supporting guidance.
    pub guidance: Vec<QualifiedId>,
}

/// A feedback or rework link to an upstream task.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct BackwardLink {
    /// Upstream task.
    pub to: QualifiedId,
    /// When the link is taken.
    pub condition: String,
}

/// Roles involved in a task.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Responsibilities {
    /// Roles doing the work.
    pub responsible: Vec<QualifiedId>,
    /// The single role answerable for the work.
    pub accountable: QualifiedId,
    /// Roles helping the responsible roles (RASIC only).
    pub support: Vec<QualifiedId>,
    /// Roles whose opinion is sought.
    pub consulted: Vec<QualifiedId>,
    /// Roles kept informed.
    pub informed: Vec<QualifiedId>,
}

/// An activity, with its fields as they apply in the process.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Activity {
    /// Shared fields.
    pub common: Common,
    /// Informative level.
    pub level: ActivityLevel,
    /// Children, in display order.
    pub children: Vec<QualifiedId>,
    /// Sibling elements that must be done first.
    pub after: Vec<QualifiedId>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(text: &str) -> Id {
        Id::new(text).unwrap()
    }

    #[test]
    fn qualified_id_writes_every_alias() {
        let local = QualifiedId::new(vec![], id("x"));
        let nested = QualifiedId::new(vec![id("corp"), id("base")], id("x"));
        assert_eq!(local.to_string(), "x");
        assert_eq!(nested.to_string(), "corp:base:x");
        assert!(local.is_local());
        assert!(!nested.is_local());
    }

    #[test]
    fn local_elements_sort_first() {
        let local = QualifiedId::new(vec![], id("z"));
        let external = QualifiedId::new(vec![id("a")], id("a"));
        assert!(local < external);
    }
}
