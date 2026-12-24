//! Flow diagram of a process, as a Mermaid flowchart.
//!
//! Activities are subgraphs holding their children; an activity without
//! children is a plain node. Forward links are solid arrows from the
//! earlier element to the later one, feedback links dotted arrows and
//! rework links thick arrows, both labelled with their condition.

use std::collections::BTreeMap;

use super::markdown::one_line;
use crate::resolved::{self, Node, QualifiedId};

/// Explains the arrows, below the diagram.
pub(super) const LEGEND: &str = "Solid arrows are forward links (`after`), dotted arrows feedback links and thick arrows rework links, labelled with their condition.";

/// The Mermaid code block of the flow of a process, or `None` when its tree
/// is empty.
pub(super) fn diagram(process: &resolved::Process) -> Option<String> {
    let walked = process.walk();
    if walked.is_empty() {
        return None;
    }
    // Mermaid ids are generated in display order: qualified ids hold `:`.
    let ids: BTreeMap<&QualifiedId, String> = walked
        .iter()
        .enumerate()
        .map(|(index, (id, _, _))| (*id, format!("n{index}")))
        .collect();
    let mut lines = vec!["```mermaid".to_owned(), "flowchart LR".to_owned()];
    // Closes the subgraphs deeper than the next node.
    let mut open: Vec<usize> = Vec::new();
    for (id, node, depth) in &walked {
        while open.last().is_some_and(|&d| d >= *depth) {
            open.pop();
            lines.push(format!("{}end", indent(open.len())));
        }
        let label = label(&node.common().name);
        match node {
            Node::Activity(activity) if !activity.children.is_empty() => {
                lines.push(format!(
                    "{}subgraph {}[\"{label}\"]",
                    indent(*depth),
                    ids[id]
                ));
                open.push(*depth);
            }
            _ => lines.push(format!("{}{}[\"{label}\"]", indent(*depth), ids[id])),
        }
    }
    while open.pop().is_some() {
        lines.push(format!("{}end", indent(open.len())));
    }
    for (id, node, _) in &walked {
        for before in node.after() {
            if let Some(before) = ids.get(before) {
                lines.push(format!("  {before} --> {}", ids[id]));
            }
        }
    }
    for (id, node, _) in &walked {
        let Node::Task(task) = node else {
            continue;
        };
        let links = [("-.->", &task.feedback), ("==>", &task.rework)];
        for (arrow, links) in links {
            for link in links {
                if let Some(to) = ids.get(&link.to) {
                    lines.push(format!(
                        "  {} {arrow}|\"{}\"| {to}",
                        ids[id],
                        label(&link.condition)
                    ));
                }
            }
        }
    }
    lines.push("```".to_owned());
    Some(lines.join("\n"))
}

fn indent(depth: usize) -> String {
    "  ".repeat(depth + 1)
}

/// Text of a quoted Mermaid label: on one line, with the characters that
/// Mermaid or HTML would interpret written as entity codes.
fn label(text: &str) -> String {
    let mut label = String::new();
    for c in one_line(text).chars() {
        match c {
            '#' => label.push_str("#35;"),
            '"' => label.push_str("#quot;"),
            '<' => label.push_str("#lt;"),
            '>' => label.push_str("#gt;"),
            '&' => label.push_str("#amp;"),
            _ => label.push(c),
        }
    }
    label
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ActivityLevel, Description, Id, Status};
    use crate::resolved::{Activity, Common, Process, Responsibilities, Task};

    fn qid(id: &str) -> QualifiedId {
        QualifiedId::new(Vec::new(), Id::new(id).unwrap())
    }

    fn common(name: &str) -> Common {
        Common {
            name: name.to_owned(),
            status: Status::Draft,
            description: Description::Inline(String::new()),
            tags: Vec::new(),
            overridden: false,
        }
    }

    fn activity(name: &str, children: &[&str]) -> Node {
        Node::Activity(Activity {
            common: common(name),
            level: ActivityLevel::Activity,
            children: children.iter().map(|c| qid(c)).collect(),
            after: Vec::new(),
        })
    }

    fn task(name: &str) -> Node {
        Node::Task(Box::new(Task {
            common: common(name),
            inputs: Vec::new(),
            outputs: Vec::new(),
            entry_criteria: Vec::new(),
            exit_criteria: Vec::new(),
            after: Vec::new(),
            feedback: Vec::new(),
            rework: Vec::new(),
            responsibilities: Responsibilities {
                responsible: Vec::new(),
                accountable: qid("r"),
                support: Vec::new(),
                consulted: Vec::new(),
                informed: Vec::new(),
            },
            guidance: Vec::new(),
        }))
    }

    #[test]
    fn nested_activities_close_their_subgraphs() {
        let process = Process {
            children: vec![qid("a"), qid("c"), qid("t3")],
            nodes: [
                (qid("a"), activity("A", &["b", "t2"])),
                (qid("b"), activity("B", &["t1"])),
                (qid("c"), activity("Empty", &[])),
                (qid("t1"), task("T1")),
                (qid("t2"), task("T2")),
                (qid("t3"), task("T3")),
            ]
            .into_iter()
            .collect(),
        };
        let rendered = diagram(&process).unwrap();
        insta::assert_snapshot!(rendered, @r#"
        ```mermaid
        flowchart LR
          subgraph n0["A"]
            subgraph n1["B"]
              n2["T1"]
            end
            n3["T2"]
          end
          n4["Empty"]
          n5["T3"]
        ```
        "#);
    }

    #[test]
    fn empty_tree_has_no_diagram() {
        let process = Process {
            children: Vec::new(),
            nodes: BTreeMap::new(),
        };
        assert_eq!(diagram(&process), None);
    }

    #[test]
    fn label_escapes_quotes_and_html() {
        assert_eq!(
            label("Say \"hi\" <b>& #1\nnow"),
            "Say #quot;hi#quot; #lt;b#gt;#amp; #35;1 now"
        );
    }
}
