//! Data model shared by scan / plan / context / emit.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Inventory {
    pub root: String,
    pub modules: Vec<String>,
    pub manifests: Vec<ManifestInfo>,
    pub sources: Vec<SourceInfo>,
    pub resources: ResourceSummary,
    pub native_libs: Vec<String>,
    pub gradle_files: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ResourceSummary {
    pub layouts: Vec<String>,
    pub values: Vec<String>,
    pub drawables: Vec<String>,
    pub mipmaps: Vec<String>,
    pub xml: Vec<String>,
    pub raw: Vec<String>,
    pub others: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ManifestInfo {
    pub path: String,
    pub package: Option<String>,
    pub namespace: Option<String>,
    pub min_sdk: Option<u32>,
    pub target_sdk: Option<u32>,
    pub permissions: Vec<String>,
    pub components: Vec<ComponentInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComponentInfo {
    pub kind: String,
    pub name: String,
    pub exported: Option<bool>,
    pub permission: Option<String>,
    pub actions: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceInfo {
    pub path: String,
    pub language: String,
    pub lines: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceAnalysis {
    pub path: String,
    pub language: String,
    pub package: Option<String>,
    pub imports: Vec<String>,
    pub classes: Vec<ClassInfo>,
    pub android_apis: Vec<String>,
    pub uses_jni: bool,
    pub uses_reflection: bool,
    pub uses_coroutines: bool,
    pub line_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClassInfo {
    pub name: String,
    pub kind: String,
    pub extends: Option<String>,
    pub implements: Vec<String>,
    pub annotations: Vec<String>,
    pub methods: Vec<MethodInfo>,
    pub fields: Vec<FieldInfo>,
    pub start_line: usize,
    pub end_line: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MethodInfo {
    pub name: String,
    pub visibility: String,
    pub params: Vec<String>,
    pub returns: Option<String>,
    pub is_static: bool,
    pub is_native: bool,
    pub is_abstract: bool,
    pub annotations: Vec<String>,
    pub start_line: usize,
    pub end_line: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FieldInfo {
    pub name: String,
    pub ty: String,
    pub visibility: String,
    pub is_static: bool,
    pub annotations: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FilePlan {
    pub path: String,
    pub language: String,
    pub classification: String,
    pub risk: String,
    pub reasons: Vec<String>,
    pub suggested_crate: String,
    pub suggested_module: String,
    pub android_apis: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PlanStats {
    pub total: usize,
    pub pure: usize,
    pub logic: usize,
    pub ui: usize,
    pub platform: usize,
    pub native: usize,
    pub unsupported: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MigrationPlan {
    pub generated_by: String,
    pub root: String,
    pub inventory: Inventory,
    pub analyses: Vec<SourceAnalysis>,
    pub files: Vec<FilePlan>,
    pub order: Vec<String>,
    pub stats: PlanStats,
}
