//! Workspace-wide structural hygiene checks that run automatically with `cargo test`.
//!
//! Clippy checks per-function length and complexity (configured in `clippy.toml`),
//! while this test enforces per-file size limits across `crates/*/src` and
//! `apps/*/src` so concerns stay cleanly separated into focused submodules.

use std::fs;
use std::path::{Path, PathBuf};

/// Maximum lines of production code (lines before `#[cfg(test)]`) per `.rs` source file.
const MAX_PROD_LINES: usize = 300;

/// Maximum total lines (including inline `#[cfg(test)]` tests) per `.rs` source file.
const MAX_TOTAL_LINES: usize = 500;

fn workspace_root() -> Option<PathBuf> {
    let core_manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    core_manifest_dir
        .parent()
        .and_then(Path::parent)
        .map(Path::to_path_buf)
}

fn collect_rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_rs_files(&path, out);
        } else if path.extension().and_then(|s| s.to_str()) == Some("rs") {
            out.push(path);
        }
    }
}

fn count_prod_and_total_lines(content: &str) -> (usize, usize) {
    let mut total = 0usize;
    let mut prod = 0usize;
    let mut in_test_section = false;

    for line in content.lines() {
        total += 1;
        if !in_test_section && line.trim_start().starts_with("#[cfg(test)]") {
            in_test_section = true;
        }
        if !in_test_section {
            prod += 1;
        }
    }

    (prod, total)
}

#[test]
fn source_files_stay_modular_and_within_line_limits() {
    let root = workspace_root().expect("crates/core should live two levels below workspace root");
    let mut src_roots = Vec::new();

    for top in ["crates", "apps"] {
        let top_dir = root.join(top);
        if let Ok(entries) = fs::read_dir(&top_dir) {
            for entry in entries.flatten() {
                for src in ["src", "src-tauri/src"] {
                    let src_dir = entry.path().join(src);
                    if src_dir.is_dir() {
                        src_roots.push(src_dir);
                    }
                }
            }
        }
    }

    let mut files = Vec::new();
    for src_root in &src_roots {
        collect_rs_files(src_root, &mut files);
    }
    files.sort();
    assert!(
        !files.is_empty(),
        "expected to find workspace Rust source files under crates/*/src or apps/*/src"
    );

    let mut violations = Vec::new();
    for file in files {
        let content = fs::read_to_string(&file).expect("read Rust source file");
        let (prod_lines, total_lines) = count_prod_and_total_lines(&content);
        let rel = file.strip_prefix(&root).unwrap_or(&file).display();

        if prod_lines > MAX_PROD_LINES {
            violations.push(format!(
                "- {rel}: {prod_lines} production lines (limit: {MAX_PROD_LINES}). \
                 Split distinct responsibilities into focused submodules."
            ));
        } else if total_lines > MAX_TOTAL_LINES {
            violations.push(format!(
                "- {rel}: {total_lines} total lines including inline tests (limit: {MAX_TOTAL_LINES}). \
                 Move large test suites to a sibling `tests.rs` or crate `tests/` directory."
            ));
        }
    }

    assert!(
        violations.is_empty(),
        "Source file size limits exceeded:\n{}\n\
         Keep modules cohesive and small rather than accumulating monolithic files.",
        violations.join("\n")
    );
}
