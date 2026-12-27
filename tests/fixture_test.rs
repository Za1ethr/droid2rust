use droid2rust::{run_all, run_plan, run_scan};
use std::fs;
use std::path::PathBuf;

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/android-sample")
}

#[test]
fn scan_finds_manifest_and_sources() {
    let inv = run_scan(&fixture()).unwrap();
    assert_eq!(inv.manifests.len(), 1);
    assert_eq!(
        inv.manifests[0].package.as_deref(),
        Some("com.example.sample")
    );
    assert_eq!(
        inv.manifests[0].permissions,
        vec!["android.permission.INTERNET"]
    );
    assert_eq!(inv.sources.len(), 4);
    assert_eq!(inv.resources.layouts.len(), 1);
    assert_eq!(inv.resources.values.len(), 1);
}

#[test]
fn plan_classifies_fixture() {
    let plan = run_plan(&fixture()).unwrap();
    assert_eq!(plan.stats.total, 4);
    assert_eq!(plan.stats.pure, 2);
    assert_eq!(plan.stats.ui, 1);
    assert_eq!(plan.stats.native, 1);
    let math = plan
        .files
        .iter()
        .find(|f| f.path.ends_with("MathUtils.java"))
        .unwrap();
    assert_eq!(math.classification, "pure");
    assert_eq!(math.suggested_crate, "domain");
    let native = plan
        .files
        .iter()
        .find(|f| f.path.ends_with("NativeBridge.java"))
        .unwrap();
    assert_eq!(native.classification, "native");
}

#[test]
fn end_to_end_generates_artifacts() {
    let out = std::env::temp_dir().join(format!("droid2rust-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&out);
    let plan = run_all(&fixture(), &out).unwrap();
    assert_eq!(plan.stats.total, 4);
    assert!(out.join("plan.json").exists());
    assert!(out.join("report.md").exists());
    assert!(out.join("context/tasks.json").exists());
    assert!(out.join("rust/Cargo.toml").exists());
    let repo = fs::read_to_string(out.join("rust/crates/domain/src/user_repository.rs")).unwrap();
    assert!(repo.contains("pub struct User"));
    assert!(repo.contains("pub fn find(&self, id: i64) -> Option<User>"));
    let bridge =
        fs::read_to_string(out.join("rust/crates/android-bridge/src/native_bridge.rs")).unwrap();
    assert!(bridge.contains("Java_com_example_sample_NativeBridge_nativeAdd"));
    assert!(out.join("rust/task-map.json").exists());

    let tasks: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(out.join("context/tasks.json")).unwrap()).unwrap();
    let math = tasks
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["source"].as_str().unwrap().ends_with("MathUtils.java"))
        .unwrap();
    let details = math["method_details"].as_array().unwrap();
    assert_eq!(details.len(), 3); // constructor + add + factorial
    assert!(details.iter().any(|m| m["name"] == "MathUtils.add"));
    assert!(details.iter().any(|m| m["name"] == "MathUtils.factorial"));
    assert!(math["blockers"].as_array().unwrap().is_empty());

    let report = droid2rust::run_status(&out).unwrap();
    assert_eq!(report.total, 4);
    assert_eq!(report.bridge, 2);
    let _ = fs::remove_dir_all(&out);
}
