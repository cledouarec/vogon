//! Source files read while loading a workspace, and locations inside them.

use std::path::{Path, PathBuf};

use miette::{MietteError, MietteSpanContents, SourceCode, SourceSpan, SpanContents};

/// Identifies a file in [`Sources`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SourceId(usize);

/// A byte range in a source file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Span {
    /// File holding the range.
    pub source: SourceId,
    /// Offset of the first byte.
    pub offset: usize,
    /// Length in bytes.
    pub len: usize,
}

/// A text file read while loading a workspace.
#[derive(Debug)]
pub struct SourceFile {
    name: String,
    path: PathBuf,
    text: String,
}

impl SourceFile {
    /// Name shown in diagnostics: the path relative to the workspace root,
    /// with `/` separators on every platform.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Path of the file on disk.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Content of the file.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// One-based line and column (in characters) of a byte offset.
    pub fn line_column(&self, offset: usize) -> (usize, usize) {
        let before = &self.text[..self.text.floor_char_boundary(offset)];
        let line = before.matches('\n').count() + 1;
        let line_start = before.rfind('\n').map_or(0, |i| i + 1);
        let column = before[line_start..].chars().count() + 1;
        (line, column)
    }

    /// Byte offset of a one-based line and column (in characters), clamped to
    /// the end of the line and of the file.
    pub(crate) fn offset_of(&self, line: usize, column: usize) -> usize {
        let mut offset = 0;
        for _ in 1..line {
            match self.text[offset..].find('\n') {
                Some(i) => offset += i + 1,
                None => return self.text.len(),
            }
        }
        let rest = &self.text[offset..];
        let line_end = rest.find('\n').unwrap_or(rest.len());
        let in_line = rest[..line_end]
            .char_indices()
            .nth(column.saturating_sub(1))
            .map_or(line_end, |(i, _)| i);
        offset + in_line
    }
}

impl SourceCode for SourceFile {
    fn read_span<'a>(
        &'a self,
        span: &SourceSpan,
        context_lines_before: usize,
        context_lines_after: usize,
    ) -> Result<Box<dyn SpanContents<'a> + 'a>, MietteError> {
        let contents = self
            .text
            .read_span(span, context_lines_before, context_lines_after)?;
        // miette counts the column of a span start in bytes; diagnostics
        // count characters, like editors.
        let column = if context_lines_before == 0 {
            self.line_column(span.offset()).1 - 1
        } else {
            contents.column()
        };
        Ok(Box::new(MietteSpanContents::new_named(
            self.name.clone(),
            contents.data(),
            *contents.span(),
            contents.line(),
            column,
            contents.line_count(),
        )))
    }
}

/// Every file read while loading a workspace.
#[derive(Debug, Default)]
pub struct Sources {
    files: Vec<SourceFile>,
}

impl Sources {
    pub(crate) fn add(&mut self, name: String, path: PathBuf, text: String) -> SourceId {
        self.files.push(SourceFile { name, path, text });
        SourceId(self.files.len() - 1)
    }

    /// The file with the given id.
    pub fn get(&self, id: SourceId) -> &SourceFile {
        &self.files[id.0]
    }

    /// `name:line:column` of the start of a span.
    pub fn position(&self, span: Span) -> String {
        let file = self.get(span.source);
        let (line, column) = file.line_column(span.offset);
        format!("{}:{line}:{column}", file.name())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(text: &str) -> SourceFile {
        SourceFile {
            name: "f.yaml".into(),
            path: PathBuf::from("f.yaml"),
            text: text.into(),
        }
    }

    #[test]
    fn line_column_counts_characters_not_bytes() {
        let f = file("é: x\nàb: y\n");
        let offset = f.text().find("b:").unwrap();
        assert_eq!(f.line_column(offset), (2, 2));
    }

    #[test]
    fn offset_of_is_the_inverse_of_line_column() {
        let f = file("é: x\nàb: y\n");
        let offset = f.text().find("b:").unwrap();
        assert_eq!(f.offset_of(2, 2), offset);
    }

    #[test]
    fn offset_of_clamps_past_the_end() {
        let f = file("ab\ncd");
        assert_eq!(f.offset_of(1, 10), 2);
        assert_eq!(f.offset_of(2, 10), 5);
        assert_eq!(f.offset_of(9, 1), 5);
    }

    #[test]
    fn position_formats_name_line_and_column() {
        let mut sources = Sources::default();
        let id = sources.add(
            "a/b.yaml".into(),
            PathBuf::from("b.yaml"),
            "x\n  y\n".into(),
        );
        let span = Span {
            source: id,
            offset: 4,
            len: 1,
        };
        assert_eq!(sources.position(span), "a/b.yaml:2:3");
    }
}
