//! `droid2rust status`: derive translation progress from generated files.
use crate::model::MigrationPlan;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileStatus {
    pub path: String,
    pub classification: String,
    pub module: String,
    pub crate_name: String,
    pub status: String,
    pub todos: usize,
    pub methods: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct StatusReport {
    pub total: usize,
    pub done: usize,
    pub partial: usize,
    pub todo: usize,
    pub bridge: usize,
    pub missing: usize,
    pub files: Vec<FileStatus>,
}

pub fn compute_status(out_dir: &Path) -> Result<StatusReport> {
    let plan_path = out_dir.join("plan.json");
    let text =
        fs::read_to_string(&plan_path).with_context(|| format!("read {}", plan_path.display()))?;
    let plan: MigrationPlan =
        serde_json::from_str(&text).with_context(|| format!("parse {}", plan_path.display()))?;
    let rust_dir = out_dir.join("rust");
    let mut report = StatusReport {
        total: plan.files.len(),
        ..Default::default()
    };

    for fp in &plan.files {
        let dir = if fp.suggested_crate == "domain" {
            "crates/domain/src"
        } else {
            "crates/android-bridge/src"
        };
        let module_file = rust_dir
            .join(dir)
            .join(format!("{}.rs", fp.suggested_module));
        let content = fs::read_to_string(&module_file).ok();
        let todos = content
            .as_deref()
            .map(|s| s.matches("todo!(").count())
            .unwrap_or(0);
        let methods: usize = plan
            .analyses
            .iter()
            .find(|a| a.path == fp.path)
            .map(|a| a.classes.iter().map(|c| c.methods.len()).sum())
            .unwrap_or(0);

        let status = if content.is_none() {
            "missing"
        } else if fp.classification == "pure" || fp.classification == "logic" {
            if todos == 0 {
                "done"
            } else if methods > 0 && todos < methods {
                "partial"
            } else {
                "todo"
            }
        } else {
            "bridge"
        };

        match status {
            "done" => report.done += 1,
            "partial" => report.partial += 1,
            "todo" => report.todo += 1,
            "bridge" => report.bridge += 1,
            _ => report.missing += 1,
        }
        report.files.push(FileStatus {
            path: fp.path.clone(),
            classification: fp.classification.clone(),
            module: fp.suggested_module.clone(),
            crate_name: fp.suggested_crate.clone(),
            status: status.to_string(),
            todos,
            methods,
        });
    }
    Ok(report)
}

pub fn write_status(report: &StatusReport, out_dir: &Path) -> Result<()> {
    fs::create_dir_all(out_dir)?;
    fs::write(
        out_dir.join("progress.json"),
        serde_json::to_string_pretty(report)?,
    )?;
    let mut md = String::new();
    md.push_str("# Translation progress\n\n");
    md.push_str(&format!(
        "- total: {}\n- done: {}\n- partial: {}\n- todo: {}\n- bridge (kept in Java/Kotlin): {}\n- missing: {}\n\n",
        report.total, report.done, report.partial, report.todo, report.bridge, report.missing
    ));
    md.push_str("| File | Class | Status | todo!() | methods |\n|---|---|---|---|---|\n");
    for f in &report.files {
        md.push_str(&format!(
            "| `{}` | {} | {} | {} | {} |\n",
            f.path, f.classification, f.status, f.todos, f.methods
        ));
    }
    fs::write(out_dir.join("progress.md"), md)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_statuses() {
        let out = std::env::temp_dir().join(format!("d2r-status-{}", std::process::id()));
        let _ = fs::remove_dir_all(&out);
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/android-sample");
        let plan = crate::run_all(&root, &out).unwrap();
        let report = compute_status(&out).unwrap();
        assert_eq!(report.total, plan.files.len());
        assert_eq!(report.bridge, 2); // ui + native
        assert_eq!(report.todo + report.partial + report.done, 2); // pure files
        let _ = fs::remove_dir_all(&out);
    }
}
