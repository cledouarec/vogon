//! Resolution of tailored processes: the base process is resolved first, then
//! the tailoring operations are applied in order. Reports E0501 to E0504, the
//! elements placed twice into a tree (E0104) and fields set by `override` on
//! an element of the wrong kind (E0103).
//!
//! A tailored process mixes elements of several workspaces: an element is
//! identified by a [`Key`], the index of its workspace in a [`Universe`] and
//! its id.

use std::collections::{BTreeMap, BTreeSet};

use crate::diagnostic::{Code, Diagnostic};
use crate::model::{
    BackwardLink, Element, Id, Kind, OverrideFields, Position, Process, Reference, Structure,
    TailoringOperation, Target, Workspace,
};
use crate::source::Sources;

/// An element of a workspace of the [`Universe`].
pub(super) type Key<'a> = (usize, &'a Id);

struct Space<'a> {
    workspace: &'a Workspace,
    /// Index of each dependency, by alias.
    dependencies: BTreeMap<&'a Id, usize>,
    /// Prefix of the elements of this workspace, as written in the root
    /// workspace: `corp:`, or `corp:base:` for a dependency of `corp` that
    /// the root workspace does not declare.
    prefix: String,
}

/// A workspace, at index 0, and every workspace it depends on, directly or
/// not, each once.
pub(super) struct Universe<'a> {
    spaces: Vec<Space<'a>>,
}

impl<'a> Universe<'a> {
    pub(super) fn new(root: &'a Workspace) -> Self {
        let mut spaces = vec![Space {
            workspace: root,
            dependencies: BTreeMap::new(),
            prefix: String::new(),
        }];
        // Breadth first, so that the prefix of a workspace is the shortest.
        let mut next = 0;
        while next < spaces.len() {
            let workspace = spaces[next].workspace;
            let mut dependencies = BTreeMap::new();
            for (alias, dependency) in &workspace.dependencies {
                let dependency: &'a Workspace = dependency;
                let known = spaces
                    .iter()
                    .position(|s| std::ptr::eq(s.workspace, dependency));
                let index = known.unwrap_or_else(|| {
                    let prefix = format!("{}{alias}:", spaces[next].prefix);
                    spaces.push(Space {
                        workspace: dependency,
                        dependencies: BTreeMap::new(),
                        prefix,
                    });
                    spaces.len() - 1
                });
                dependencies.insert(alias, index);
            }
            spaces[next].dependencies = dependencies;
            next += 1;
        }
        Self { spaces }
    }

    /// The root workspace.
    pub(super) fn root(&self) -> &'a Workspace {
        self.spaces[0].workspace
    }

    /// Element designated by a reference written in the workspace `space`.
    pub(super) fn key(&self, space: usize, reference: &'a Reference) -> Option<Key<'a>> {
        match &reference.target {
            Target::Local(id) => Some((space, id)),
            Target::External { alias, id } => {
                Some((*self.spaces[space].dependencies.get(alias)?, id))
            }
        }
    }

    pub(super) fn element(&self, key: Key<'a>) -> Option<&'a Element> {
        self.spaces[key.0].workspace.elements.get(key.1)
    }

    /// The element as written in the root workspace.
    pub(super) fn name(&self, key: Key<'_>) -> String {
        format!("{}{}", self.spaces[key.0].prefix, key.1)
    }

    fn links(&self, space: usize, references: &'a [Reference]) -> Vec<Link<'a>> {
        references
            .iter()
            .filter_map(|reference| {
                Some(Link {
                    to: self.key(space, reference)?,
                    reference,
                })
            })
            .collect()
    }

    fn keys(&self, space: usize, references: &'a [Reference]) -> Vec<Key<'a>> {
        references
            .iter()
            .filter_map(|reference| self.key(space, reference))
            .collect()
    }

    fn backward_links(&self, space: usize, links: &'a [BackwardLink]) -> Vec<Link<'a>> {
        links
            .iter()
            .filter_map(|link| {
                Some(Link {
                    to: self.key(space, &link.to)?,
                    reference: &link.to,
                })
            })
            .collect()
    }

    /// The node of a task or an activity of the workspace `space`.
    fn node(&self, space: usize, element: &'a Element) -> Option<Node<'a>> {
        Some(match element {
            Element::Task(task) => Node {
                kind: Kind::Task,
                children: Vec::new(),
                after: self.links(space, &task.after),
                feedback: self.backward_links(space, &task.feedback),
                rework: self.backward_links(space, &task.rework),
                inputs: self.links(space, &task.inputs),
                outputs: self.keys(space, &task.outputs),
            },
            Element::Activity(activity) => Node {
                kind: Kind::Activity,
                children: self.keys(space, &activity.contains),
                after: self.links(space, &activity.after),
                feedback: Vec::new(),
                rework: Vec::new(),
                inputs: Vec::new(),
                outputs: Vec::new(),
            },
            _ => return None,
        })
    }
}

/// A link to another element, with the reference that writes it.
#[derive(Debug, Clone, Copy)]
pub(super) struct Link<'a> {
    pub(super) to: Key<'a>,
    pub(super) reference: &'a Reference,
}

/// A task or an activity in the tree of a process, with the fields that
/// `override` operations set.
#[derive(Debug, Clone)]
pub(super) struct Node<'a> {
    pub(super) kind: Kind,
    pub(super) children: Vec<Key<'a>>,
    pub(super) after: Vec<Link<'a>>,
    pub(super) feedback: Vec<Link<'a>>,
    pub(super) rework: Vec<Link<'a>>,
    pub(super) inputs: Vec<Link<'a>>,
    pub(super) outputs: Vec<Key<'a>>,
}

impl<'a> Node<'a> {
    pub(super) fn is_task(&self) -> bool {
        self.kind == Kind::Task
    }

    /// `after`, `feedback` and `rework`, with the name of the field.
    fn links(&self) -> impl Iterator<Item = (&'static str, &Link<'a>)> {
        let after = self.after.iter().map(|l| ("after", l));
        let feedback = self.feedback.iter().map(|l| ("feedback", l));
        let rework = self.rework.iter().map(|l| ("rework", l));
        after.chain(feedback).chain(rework)
    }
}

/// The tree of a process, tailoring applied.
#[derive(Debug, Clone, Default)]
pub(super) struct ProcessTree<'a> {
    /// Children of the process.
    pub(super) roots: Vec<Key<'a>>,
    /// Every task and activity of the tree.
    pub(super) nodes: BTreeMap<Key<'a>, Node<'a>>,
}

impl<'a> ProcessTree<'a> {
    /// Parent of every node: an activity, or `None` for the children of the
    /// process.
    pub(super) fn parents(&self) -> BTreeMap<Key<'a>, Option<Key<'a>>> {
        let mut parents: BTreeMap<Key<'a>, Option<Key<'a>>> =
            self.roots.iter().map(|&root| (root, None)).collect();
        for (&key, node) in &self.nodes {
            for &child in &node.children {
                parents.insert(child, Some(key));
            }
        }
        parents
    }

    /// The tasks of `key`: itself if it is a task, the tasks below it if it
    /// is an activity.
    pub(super) fn tasks_of(&self, key: Key<'a>) -> Vec<Key<'a>> {
        let mut tasks = Vec::new();
        let mut stack = vec![key];
        while let Some(key) = stack.pop() {
            let Some(node) = self.nodes.get(&key) else {
                continue;
            };
            if node.is_task() {
                tasks.push(key);
            }
            stack.extend(node.children.iter().copied());
        }
        tasks
    }

    /// The list holding `key`: the children of its parent, or the roots.
    fn siblings_mut(&mut self, key: Key<'a>) -> Option<&mut Vec<Key<'a>>> {
        if self.roots.contains(&key) {
            return Some(&mut self.roots);
        }
        self.nodes
            .values_mut()
            .map(|node| &mut node.children)
            .find(|children| children.contains(&key))
    }

    /// Detaches `key` from its parent and removes its subtree; returns the
    /// keys removed.
    fn remove(&mut self, key: Key<'a>) -> Vec<Key<'a>> {
        if let Some(siblings) = self.siblings_mut(key) {
            siblings.retain(|k| *k != key);
        }
        let mut removed = Vec::new();
        let mut stack = vec![key];
        while let Some(key) = stack.pop() {
            if let Some(node) = self.nodes.remove(&key) {
                stack.extend(node.children);
                removed.push(key);
            }
        }
        removed
    }
}

/// Resolves the tailored processes of the root workspace of `universe`, and
/// returns the tree of each one that resolves, with its key.
pub(super) fn check<'a>(
    universe: &Universe<'a>,
    sources: &Sources,
    diagnostics: &mut Vec<Diagnostic>,
) -> Vec<(Key<'a>, ProcessTree<'a>)> {
    let mut resolver = Resolver {
        universe,
        sources,
        trees: BTreeMap::new(),
        stack: Vec::new(),
        diagnostics: Vec::new(),
    };
    let mut trees = Vec::new();
    for (id, element) in &universe.root().elements {
        if let Element::Process(Process {
            structure: Structure::Extends { .. },
            ..
        }) = element
            && let Some(tree) = resolver.tree((0, id))
        {
            trees.push(((0, id), tree));
        }
    }
    diagnostics.extend(resolver.diagnostics);
    trees
}

struct Resolver<'u, 'a> {
    universe: &'u Universe<'a>,
    sources: &'u Sources,
    /// Trees already resolved; `None` when the process does not resolve.
    trees: BTreeMap<Key<'a>, Option<ProcessTree<'a>>>,
    /// Processes being resolved, outermost first.
    stack: Vec<Key<'a>>,
    diagnostics: Vec<Diagnostic>,
}

/// A process being tailored: its tree so far, and what the operations did.
struct Tailored<'a> {
    /// Workspace of the tailored process, where its operations are written.
    space: usize,
    /// The base process.
    base: Key<'a>,
    /// The tree, with the operations applied so far.
    tree: ProcessTree<'a>,
    /// Elements of the tree of the base process.
    inherited: BTreeSet<Key<'a>>,
    /// Elements targeted by an operation, with the reference.
    targeted: BTreeMap<Key<'a>, &'a Reference>,
    /// Elements removed or replaced, with the index of the operation and
    /// the element it targets.
    removed: BTreeMap<Key<'a>, (usize, Key<'a>)>,
}

impl<'u, 'a> Resolver<'u, 'a> {
    /// Reports a problem of the root workspace. Dependencies are valid: any
    /// problem in them is already reported while loading them.
    fn report(&mut self, space: usize, diagnostic: Diagnostic) {
        if space == 0 {
            self.diagnostics.push(diagnostic);
        }
    }

    fn name(&self, key: Key<'_>) -> String {
        self.universe.name(key)
    }

    fn tree(&mut self, key: Key<'a>) -> Option<ProcessTree<'a>> {
        if let Some(tree) = self.trees.get(&key) {
            return tree.clone();
        }
        let Some(Element::Process(process)) = self.universe.element(key) else {
            return None;
        };
        self.stack.push(key);
        let tree = match &process.structure {
            Structure::Contains(children) => {
                let mut tree = ProcessTree::default();
                for child in children {
                    if let Some(child) = self.universe.key(key.0, child) {
                        tree.roots.push(child);
                        // E0104 guarantees that the tree has no duplicate.
                        let _ = self.insert(&mut tree, child);
                    }
                }
                Some(tree)
            }
            Structure::Extends { base, tailoring } => self.tailor(key, base, tailoring),
        };
        self.stack.pop();
        self.trees.insert(key, tree.clone());
        tree
    }

    /// Adds the nodes of `key` and of its subtree. Returns the first element
    /// that is already in the tree, if any.
    fn insert(&self, tree: &mut ProcessTree<'a>, key: Key<'a>) -> Result<(), Key<'a>> {
        let mut stack = vec![key];
        while let Some(key) = stack.pop() {
            if tree.nodes.contains_key(&key) {
                return Err(key);
            }
            let Some(element) = self.universe.element(key) else {
                continue;
            };
            let Some(node) = self.universe.node(key.0, element) else {
                continue;
            };
            stack.extend(node.children.iter().copied());
            tree.nodes.insert(key, node);
        }
        Ok(())
    }

    fn tailor(
        &mut self,
        key: Key<'a>,
        base: &'a Reference,
        tailoring: &'a [TailoringOperation],
    ) -> Option<ProcessTree<'a>> {
        let space = key.0;
        let base_key = self.universe.key(space, base)?;
        if let Some(start) = self.stack.iter().position(|k| *k == base_key) {
            let message = match &self.stack[start..] {
                [_] => format!("`{}` extends itself", self.name(key)),
                cycle => {
                    let mut message =
                        format!("`{}` extends `{}`", self.name(key), self.name(cycle[0]));
                    for next in &cycle[1..] {
                        message.push_str(&format!(", which extends `{}`", self.name(*next)));
                    }
                    message
                }
            };
            self.report(
                space,
                Diagnostic::new(Code::E0503, format!("cycle in `extends`: {message}"))
                    .with_label(base.span, "closes the cycle")
                    .with_help("a process cannot extend itself, even through other processes; extend another process, or write its tree with `contains`"),
            );
            return None;
        }
        // A base process that does not resolve is already reported.
        let tree = self.tree(base_key)?;
        let mut tailored = Tailored {
            space,
            base: base_key,
            inherited: tree.nodes.keys().copied().collect(),
            tree,
            targeted: BTreeMap::new(),
            removed: BTreeMap::new(),
        };
        let errors = self.diagnostics.len();
        for (index, operation) in tailoring.iter().enumerate() {
            self.apply(&mut tailored, index, operation);
        }
        self.still_linked(&tailored, tailoring);
        (self.diagnostics.len() == errors).then_some(tailored.tree)
    }

    /// E0504: records an element targeted by an operation. Returns `false`
    /// when an earlier operation already targets it.
    fn target(&mut self, t: &mut Tailored<'a>, key: Key<'a>, reference: &'a Reference) -> bool {
        if let Some(first) = t.targeted.get(&key) {
            let first = first.span;
            self.report(
                t.space,
                Diagnostic::new(
                    Code::E0504,
                    format!("`{}` is the target of several operations", self.name(key)),
                )
                .with_label(reference.span, "targeted again")
                .with_help(format!(
                    "an element is targeted by one operation; merge this operation with the first one, at {}",
                    self.sources.position(first)
                )),
            );
            return false;
        }
        t.targeted.insert(key, reference);
        true
    }

    /// E0501: `key` is an element of the base process, still in the tree.
    fn inherited(&mut self, t: &Tailored<'a>, key: Key<'a>, reference: &Reference) -> bool {
        if !t.inherited.contains(&key) {
            let diagnostic = Diagnostic::new(
                Code::E0501,
                format!(
                    "`{}` is not in the base process `{}`",
                    self.name(key),
                    self.name(t.base)
                ),
            )
            .with_label(reference.span, "not inherited")
            .with_help(
                "tailoring operations change the elements of the base process; place a new element with `add`",
            );
            self.report(t.space, diagnostic);
            return false;
        }
        if !t.tree.nodes.contains_key(&key) {
            let root = t.removed.get(&key).map_or(key, |(_, root)| *root);
            let diagnostic = Diagnostic::new(
                Code::E0501,
                format!(
                    "`{}` is removed with `{}` by an earlier operation",
                    self.name(key),
                    self.name(root)
                ),
            )
            .with_label(reference.span, "no longer in the process")
            .with_help("remove this operation, or the earlier one");
            self.report(t.space, diagnostic);
            return false;
        }
        true
    }

    fn apply(&mut self, t: &mut Tailored<'a>, index: usize, operation: &'a TailoringOperation) {
        let universe = self.universe;
        let space = t.space;
        match operation {
            TailoringOperation::Remove { target } => {
                let Some(key) = universe.key(space, target) else {
                    return;
                };
                if !self.target(t, key, target) || !self.inherited(t, key, target) {
                    return;
                }
                for removed in t.tree.remove(key) {
                    t.removed.insert(removed, (index, key));
                }
            }
            TailoringOperation::Replace { target, with } => {
                let (Some(key), Some(with_key)) =
                    (universe.key(space, target), universe.key(space, with))
                else {
                    return;
                };
                if !self.target(t, key, target)
                    || !self.target(t, with_key, with)
                    || !self.inherited(t, key, target)
                {
                    return;
                }
                if let Some(siblings) = t.tree.siblings_mut(key) {
                    siblings
                        .iter_mut()
                        .filter(|k| **k == key)
                        .for_each(|k| *k = with_key);
                }
                for removed in t.tree.remove(key) {
                    t.removed.insert(removed, (index, key));
                }
                self.place(t, with_key, with);
            }
            TailoringOperation::Add {
                element,
                to,
                position,
            } => {
                let (Some(key), Some(to_key)) =
                    (universe.key(space, element), universe.key(space, to))
                else {
                    return;
                };
                if !self.target(t, key, element) || !self.inherited(t, to_key, to) {
                    return;
                }
                let Some(at) = self.position(t, to_key, position) else {
                    return;
                };
                if let Some(node) = t.tree.nodes.get_mut(&to_key) {
                    node.children.insert(at, key);
                }
                self.place(t, key, element);
            }
            TailoringOperation::Override { target, set } => {
                let Some(key) = universe.key(space, target) else {
                    return;
                };
                if !self.target(t, key, target) || !self.inherited(t, key, target) {
                    return;
                }
                self.set(t, key, target, set);
            }
        }
    }

    /// Index in the children of `to` where `add` inserts its element.
    fn position(&mut self, t: &Tailored<'a>, to: Key<'a>, position: &'a Position) -> Option<usize> {
        let children = &t.tree.nodes.get(&to)?.children;
        let (landmark, after) = match position {
            Position::First => return Some(0),
            Position::Last => return Some(children.len()),
            Position::Before(landmark) => (landmark, false),
            Position::Following(landmark) => (landmark, true),
        };
        let landmark_key = self.universe.key(t.space, landmark)?;
        match children.iter().position(|k| *k == landmark_key) {
            Some(at) => Some(if after { at + 1 } else { at }),
            None => {
                let diagnostic = Diagnostic::new(
                    Code::E0501,
                    format!(
                        "`{}` is not a child of `{}`",
                        self.name(landmark_key),
                        self.name(to)
                    ),
                )
                .with_label(landmark.span, format!("not in `{}`", self.name(to)))
                .with_help(
                    "a position is relative to a child of the activity receiving the element",
                );
                self.report(t.space, diagnostic);
                None
            }
        }
    }

    /// Inserts the subtree of an element placed by `add` or `replace`.
    fn place(&mut self, t: &mut Tailored<'a>, key: Key<'a>, reference: &Reference) {
        if let Err(duplicate) = self.insert(&mut t.tree, key) {
            let name = self.name(duplicate);
            let diagnostic = Diagnostic::new(
                Code::E0104,
                format!("`{name}` would be twice in the tree of the process"),
            )
            .with_label(reference.span, format!("places `{name}` again"))
            .with_help(
                "a task or an activity belongs to exactly one parent; remove one of the places",
            );
            self.report(t.space, diagnostic);
        }
    }

    /// Applies the fields of an `override` operation (E0103).
    fn set(
        &mut self,
        t: &mut Tailored<'a>,
        key: Key<'a>,
        target: &Reference,
        set: &'a OverrideFields,
    ) {
        let Some(node) = t.tree.nodes.get_mut(&key) else {
            return;
        };
        let task_fields = [
            ("inputs", set.inputs.is_some()),
            ("outputs", set.outputs.is_some()),
            ("entry_criteria", set.entry_criteria.is_some()),
            ("exit_criteria", set.exit_criteria.is_some()),
            ("feedback", set.feedback.is_some()),
            ("rework", set.rework.is_some()),
            ("responsibilities", set.responsibilities.is_some()),
            ("guidance", set.guidance.is_some()),
        ];
        let activity_fields = [("level", set.level.is_some())];
        let kind = node.kind;
        let (wrong, applies_to) = match kind {
            Kind::Activity => (task_fields.as_slice(), "tasks"),
            _ => (activity_fields.as_slice(), "activities"),
        };
        if let Some((field, _)) = wrong.iter().find(|(_, present)| *present) {
            let name = self.universe.name(key);
            let diagnostic = Diagnostic::new(
                Code::E0103,
                format!("`{field}` cannot be set on {kind} `{name}`"),
            )
            .with_label(target.span, format!("{} {kind}", article(kind)))
            .with_help(format!("`{field}` only applies to {applies_to}"));
            self.report(t.space, diagnostic);
            return;
        }
        let universe = self.universe;
        if let Some(after) = &set.after {
            node.after = universe.links(t.space, after);
        }
        if let Some(feedback) = &set.feedback {
            node.feedback = universe.backward_links(t.space, feedback);
        }
        if let Some(rework) = &set.rework {
            node.rework = universe.backward_links(t.space, rework);
        }
        if let Some(inputs) = &set.inputs {
            node.inputs = universe.links(t.space, inputs);
        }
        if let Some(outputs) = &set.outputs {
            node.outputs = universe.keys(t.space, outputs);
        }
    }

    /// E0502: links of the tailored tree to removed or replaced elements.
    fn still_linked(&mut self, t: &Tailored<'a>, tailoring: &'a [TailoringOperation]) {
        let mut by_operation: BTreeMap<usize, Vec<String>> = BTreeMap::new();
        for (source, node) in &t.tree.nodes {
            for (field, link) in node.links() {
                if let Some((operation, _)) = t.removed.get(&link.to) {
                    by_operation.entry(*operation).or_default().push(format!(
                        "`{}` (`{field}: {}` at {})",
                        self.name(*source),
                        self.name(link.to),
                        self.sources.position(link.reference.span)
                    ));
                }
            }
        }
        for (operation, links) in by_operation {
            let (target, verb) = match &tailoring[operation] {
                TailoringOperation::Remove { target } => (target, "removed"),
                TailoringOperation::Replace { target, .. } => (target, "replaced"),
                _ => unreachable!("only `remove` and `replace` remove elements"),
            };
            let Some(key) = self.universe.key(t.space, target) else {
                continue;
            };
            let count = if links.len() == 1 {
                "1 link".to_owned()
            } else {
                format!("{} links", links.len())
            };
            let diagnostic = Diagnostic::new(
                Code::E0502,
                format!("`{}` is {verb} but still linked", self.name(key)),
            )
            .with_label(target.span, format!("{count} to rewire"))
            .with_help(format!(
                "rewire with `override`: {}; Vogon never rewires a flow on its own",
                links.join(", ")
            ));
            self.report(t.space, diagnostic);
        }
    }
}

fn article(kind: Kind) -> &'static str {
    match kind {
        Kind::Activity => "an",
        _ => "a",
    }
}
