//! `droid2rust check`: run `cargo check` on the generated workspace and map
//! compiler errors back to the original Android source files.
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckError {
    pub file: Option<String>,
    pub line: Option<u32>,
    pub message: String,
    /// Original Android source path, resolved through `task-map.json`.
    pub source: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckReport {
    pub workspace: String,
    pub success: bool,
    pub exit_code: Option<i32>,
    pub errors: Vec<CheckError>,
    pub raw_tail: String,
}

pub fn load_task_map(workspace: &Path) -> HashMap<String, String> {
    fs::read_to_string(workspace.join("task-map.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn parse_cargo_json(stdout: &str, task_map: &HashMap<String, String>) -> Vec<CheckError> {
    let mut errors = Vec::new();
    for line in stdout.lines() {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else {
            continue;
        };
        if v.get("reason").and_then(|x| x.as_str()) != Some("compiler-message") {
            continue;
        }
        let Some(msg) = v.get("message") else {
            continue;
        };
        if msg.get("level").and_then(|x| x.as_str()) != Some("error") {
            continue;
        }
        let message = msg
            .get("message")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string();
        let mut file = None;
        let mut line = None;
        if let Some(spans) = msg.get("spans").and_then(|x| x.as_array()) {
            let primary = spans
                .iter()
                .find(|s| {
                    s.get("is_primary")
                        .and_then(|b| b.as_bool())
                        .unwrap_or(false)
                })
                .or_else(|| spans.first());
            if let Some(sp) = primary {
                file = sp
                    .get("file_name")
                    .and_then(|x| x.as_str())
                    .map(|s| s.to_string());
                line = sp
                    .get("line_start")
                    .and_then(|x| x.as_u64())
                    .map(|n| n as u32);
            }
        }
        let source = file.as_ref().and_then(|f| task_map.get(f)).cloned();
        errors.push(CheckError {
            file,
            line,
            message,
            source,
        });
    }
    errors
}

pub fn run_check(out_dir: &Path, cargo_bin: &str) -> Result<CheckReport> {
    let workspace = out_dir.join("rust");
    let task_map = load_task_map(&workspace);
    let output = Command::new(cargo_bin)
        .args(["check", "--message-format=json", "--quiet"])
        .current_dir(&workspace)
        .output()
        .with_context(|| format!("run `{}` in {}", cargo_bin, workspace.display()))?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let errors = parse_cargo_json(&stdout, &task_map);
    let tail: Vec<&str> = stderr.lines().rev().take(40).collect();
    let raw_tail = tail.into_iter().rev().collect::<Vec<_>>().join("\n");

    Ok(CheckReport {
        workspace: workspace.display().to_string(),
        success: output.status.success() && errors.is_empty(),
        exit_code: output.status.code(),
        errors,
        raw_tail,
    })
}

pub fn write_check_report(report: &CheckReport, out_dir: &Path) -> Result<()> {
    fs::create_dir_all(out_dir)?;
    fs::write(
        out_dir.join("check.json"),
        serde_json::to_string_pretty(report)?,
    )?;
    let mut md = String::new();
    md.push_str("# Check report\n\n");
    md.push_str(&format!("- workspace: `{}`\n", report.workspace));
    md.push_str(&format!("- success: `{}`\n", report.success));
    md.push_str(&format!("- exit code: `{:?}`\n", report.exit_code));
    md.push_str(&format!("- errors: {}\n\n", report.errors.len()));
    if !report.errors.is_empty() {
        md.push_str("## Errors\n\n");
        for e in &report.errors {
            let loc = match (&e.file, e.line) {
                (Some(f), Some(l)) => format!("`{}:{}`", f, l),
                (Some(f), None) => format!("`{}`", f),
                _ => "`<unknown>`".to_string(),
            };
            md.push_str(&format!("- {} — {}\n", loc, e.message));
            if let Some(src) = &e.source {
                md.push_str(&format!("  - source: `{}`\n", src));
            }
        }
        md.push('\n');
    }
    if !report.raw_tail.trim().is_empty() {
        md.push_str("## Tail\n\n```\n");
        md.push_str(&report.raw_tail);
        md.push_str("\n```\n");
    }
    fs::write(out_dir.join("check.md"), md)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_compiler_error() {
        let line = r#"{"reason":"compiler-message","message":{"level":"error","message":"cannot find value `x`","spans":[{"file_name":"crates/domain/src/a.rs","line_start":12,"is_primary":true}]}}"#;
        let mut map = HashMap::new();
        map.insert(
            "crates/domain/src/a.rs".to_string(),
            "src/A.java".to_string(),
        );
        let errs = parse_cargo_json(line, &map);
        assert_eq!(errs.len(), 1);
        assert_eq!(errs[0].line, Some(12));
        assert_eq!(errs[0].source.as_deref(), Some("src/A.java"));
    }

    #[test]
    fn ignores_non_errors() {
        let line = r#"{"reason":"compiler-message","message":{"level":"warning","message":"unused","spans":[]}}"#;
        assert!(parse_cargo_json(line, &HashMap::new()).is_empty());
    }
}
