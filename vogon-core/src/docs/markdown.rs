//! Building blocks of the generated GitHub-Flavored Markdown.

/// Escapes the characters that Markdown would interpret in inline text:
/// emphasis, code, links, HTML, table cells and strikethrough.
pub(super) fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for c in text.chars() {
        if matches!(
            c,
            '\\' | '`' | '*' | '_' | '[' | ']' | '<' | '>' | '|' | '~' | '#'
        ) {
            escaped.push('\\');
        }
        escaped.push(c);
    }
    escaped
}

/// Text written by users on several lines, as one line: Markdown lists and
/// table cells end at the first line break.
pub(super) fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Markdown written by users, with `\n` line endings and without trailing
/// blank lines, so that the output does not depend on the platform.
pub(super) fn block(text: &str) -> String {
    text.replace("\r\n", "\n").trim_end().to_owned()
}

/// Moves the ATX headings (`# Title`) of Markdown written by users `by`
/// levels down, at most to level 6, so that they nest under the heading of
/// the page that includes them. Fenced code blocks are left untouched.
pub(super) fn shift_headings(text: &str, by: usize) -> String {
    let mut fence: Option<char> = None;
    let lines: Vec<String> = text
        .split('\n')
        .map(|line| {
            let trimmed = line.trim_start_matches(' ');
            let indent = line.len() - trimmed.len();
            if indent > 3 {
                return line.to_owned();
            }
            if let Some(c) = trimmed.chars().next().filter(|c| matches!(c, '`' | '~'))
                && trimmed.starts_with(&c.to_string().repeat(3))
            {
                match fence {
                    None => fence = Some(c),
                    Some(open) if open == c => fence = None,
                    Some(_) => {}
                }
                return line.to_owned();
            }
            if fence.is_some() {
                return line.to_owned();
            }
            let level = trimmed.bytes().take_while(|&b| b == b'#').count();
            let rest = &trimmed[level..];
            let heading =
                (1..=6).contains(&level) && (rest.is_empty() || rest.starts_with([' ', '\t']));
            if heading {
                format!("{}{rest}", "#".repeat((level + by).min(6)))
            } else {
                line.to_owned()
            }
        })
        .collect();
    lines.join("\n")
}

/// A Markdown document made of blocks separated by blank lines.
#[derive(Debug, Default)]
pub(super) struct Page {
    text: String,
}

impl Page {
    /// Appends a block, separated from the previous one by a blank line.
    pub(super) fn block(&mut self, block: &str) {
        if !self.text.is_empty() {
            self.text.push_str("\n\n");
        }
        self.text.push_str(block);
    }

    /// Appends a heading of the given level (1 to 6).
    pub(super) fn heading(&mut self, level: usize, text: &str) {
        self.block(&format!("{} {text}", "#".repeat(level)));
    }

    /// Appends a bullet list, or `None.` when there is no item: an empty
    /// section says so explicitly.
    pub(super) fn list(&mut self, items: impl IntoIterator<Item = String>) {
        let items: Vec<String> = items.into_iter().map(|item| format!("- {item}")).collect();
        if items.is_empty() {
            self.block("None.");
        } else {
            self.block(&items.join("\n"));
        }
    }

    /// The document, ending with a single line break.
    pub(super) fn finish(mut self) -> String {
        self.text.push('\n');
        self.text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_protects_markdown_syntax() {
        assert_eq!(
            escape("a_b *c* [d](e) <f> g|h"),
            r"a\_b \*c\* \[d\](e) \<f\> g\|h"
        );
        assert_eq!(escape("Revue de conception"), "Revue de conception");
    }

    #[test]
    fn one_line_joins_lines() {
        assert_eq!(one_line("first\n  second\n"), "first second");
    }

    #[test]
    fn block_normalizes_line_endings() {
        assert_eq!(block("a\r\nb\r\n\r\n"), "a\nb");
    }

    #[test]
    fn shift_headings_nests_user_headings() {
        let text = "# Title\n\ntext #1\n## Section\n#hashtag\n    # code";
        assert_eq!(
            shift_headings(text, 2),
            "### Title\n\ntext #1\n#### Section\n#hashtag\n    # code"
        );
    }

    #[test]
    fn shift_headings_stops_at_level_6() {
        assert_eq!(shift_headings("##### Deep\n#", 3), "###### Deep\n####");
    }

    #[test]
    fn shift_headings_skips_fenced_code() {
        let text = "```sh\n# comment\n~~~\n# still code\n```\n# Title";
        assert_eq!(
            shift_headings(text, 1),
            "```sh\n# comment\n~~~\n# still code\n```\n## Title"
        );
    }

    #[test]
    fn page_separates_blocks_with_blank_lines() {
        let mut page = Page::default();
        page.heading(1, "Title");
        page.list(["a".to_owned(), "b".to_owned()]);
        page.list([]);
        assert_eq!(page.finish(), "# Title\n\n- a\n- b\n\nNone.\n");
    }
}
