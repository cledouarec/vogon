//! Every diagnostic code has a documentation page in `docs/diagnostics`,
//! listed in its index, and every page documents an existing code.

use std::fs;
use std::path::{Path, PathBuf};

use vogon_core::{Code, Level};

fn pages() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/diagnostics")
}

#[test]
fn every_code_has_a_page_with_its_level() {
    for &code in Code::ALL {
        let path = pages().join(format!("{code}.md"));
        let page = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{code}: {e}"));
        assert!(page.starts_with(&format!("# {code}: ")), "{code}: title");
        let level = match code.default_level() {
            Level::Error => "**Level**: error.",
            _ => "**Level**: warning.",
        };
        assert!(page.contains(level), "{code}: level");
        assert!(page.contains("\n## How to fix\n"), "{code}: fix");
    }
}

#[test]
fn every_page_documents_a_code() {
    for entry in fs::read_dir(pages()).unwrap() {
        let name = entry.unwrap().file_name().into_string().unwrap();
        if name == "README.md" {
            continue;
        }
        let code = name.strip_suffix(".md").expect("a Markdown page");
        assert!(code.parse::<Code>().is_ok(), "`{name}` documents no code");
    }
}

#[test]
fn index_links_every_page() {
    let index = fs::read_to_string(pages().join("README.md")).unwrap();
    for &code in Code::ALL {
        assert!(
            index.contains(&format!("- [{code}]({code}.md): ")),
            "{code}"
        );
    }
}
