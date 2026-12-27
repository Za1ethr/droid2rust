//! Discover an Android project: modules, manifests, sources, resources, native libs.
use crate::config::Config;
use crate::model::*;
use anyhow::{Context, Result};
use std::fs;
use std::path::Path;
use walkdir::WalkDir;

const IGNORED_DIRS: &[&str] = &[
    ".git",
    ".gradle",
    ".idea",
    "build",
    "node_modules",
    "out",
    ".cxx",
    ".externalNativeBuild",
    "intermediates",
    ".dart_tool",
];

fn is_ignored(entry: &walkdir::DirEntry) -> bool {
    if entry.depth() == 0 {
        return false;
    }
    entry.file_type().is_dir()
        && entry
            .file_name()
            .to_str()
            .map(|s| IGNORED_DIRS.contains(&s))
            .unwrap_or(false)
}

fn rel(path: &Path, root: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

fn attr(el: &roxmltree::Node<'_, '_>, name: &str) -> Option<String> {
    el.attributes()
        .find(|a| a.name() == name)
        .map(|a| a.value().to_string())
}

fn resolve_name(name: &str, package: Option<&str>) -> String {
    let Some(pkg) = package else {
        return name.to_string();
    };
    if name.starts_with('.') {
        format!("{}{}", pkg, name)
    } else if !name.contains('.') {
        format!("{}.{}", pkg, name)
    } else {
        name.to_string()
    }
}

pub fn parse_manifest(text: &str, path: &str) -> Result<ManifestInfo> {
    let doc = roxmltree::Document::parse(text).with_context(|| format!("parse {}", path))?;
    let root = doc.root_element();
    let package = attr(&root, "package");
    let namespace = attr(&root, "namespace");
    let mut info = ManifestInfo {
        path: path.to_string(),
        package: package.clone(),
        namespace,
        ..Default::default()
    };

    for node in root.children().filter(|n| n.is_element()) {
        match node.tag_name().name() {
            "uses-sdk" => {
                info.min_sdk = attr(&node, "minSdkVersion").and_then(|s| s.parse().ok());
                info.target_sdk = attr(&node, "targetSdkVersion").and_then(|s| s.parse().ok());
            }
            "uses-permission" => {
                if let Some(n) = attr(&node, "name") {
                    info.permissions.push(n);
                }
            }
            "application" => {
                for c in node.children().filter(|n| n.is_element()) {
                    let kind = c.tag_name().name();
                    if !matches!(
                        kind,
                        "activity" | "activity-alias" | "service" | "receiver" | "provider"
                    ) {
                        continue;
                    }
                    let raw_name = attr(&c, "name").unwrap_or_default();
                    let exported = attr(&c, "exported").map(|s| s == "true");
                    let permission = attr(&c, "permission");
                    let actions = c
                        .children()
                        .filter(|n| n.is_element() && n.tag_name().name() == "intent-filter")
                        .flat_map(|f| {
                            f.children()
                                .filter(|n| n.is_element() && n.tag_name().name() == "action")
                        })
                        .filter_map(|a| attr(&a, "name"))
                        .collect();
                    let scope = info.package.as_deref().or(info.namespace.as_deref());
                    info.components.push(ComponentInfo {
                        kind: kind.to_string(),
                        name: resolve_name(&raw_name, scope),
                        exported,
                        permission,
                        actions,
                    });
                }
            }
            _ => {}
        }
    }
    info.permissions.sort();
    info.permissions.dedup();
    Ok(info)
}

pub fn scan(root: &Path) -> Result<Inventory> {
    scan_with(root, &Config::default())
}

pub fn scan_with(root: &Path, config: &Config) -> Result<Inventory> {
    let root =
        fs::canonicalize(root).with_context(|| format!("root not found: {}", root.display()))?;
    let mut inv = Inventory {
        root: root.display().to_string(),
        modules: Vec::new(),
        manifests: Vec::new(),
        sources: Vec::new(),
        resources: ResourceSummary::default(),
        native_libs: Vec::new(),
        gradle_files: Vec::new(),
    };

    for entry in WalkDir::new(&root).into_iter().filter_entry(|e| {
        !is_ignored(e) && !(e.depth() > 0 && config.is_excluded(&rel(e.path(), &root)))
    }) {
        let entry = entry?;
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        let r = rel(path, &root);
        let file_name = path
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();

        match file_name.as_str() {
            "AndroidManifest.xml" => {
                let text = fs::read_to_string(path)?;
                match parse_manifest(&text, &r) {
                    Ok(m) => inv.manifests.push(m),
                    Err(e) => eprintln!("warning: {}: {}", r, e),
                }
            }
            "build.gradle" | "build.gradle.kts" | "settings.gradle" | "settings.gradle.kts" => {
                inv.gradle_files.push(r.clone());
                if file_name.starts_with("build.gradle") {
                    if let Some(parent) = path.parent() {
                        let m = rel(parent, &root);
                        if !inv.modules.contains(&m) {
                            inv.modules.push(m);
                        }
                    }
                }
            }
            _ => {}
        }

        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            match ext {
                "java" => inv.sources.push(SourceInfo {
                    path: r.clone(),
                    language: "java".into(),
                    lines: count_lines(path),
                }),
                "kt" => inv.sources.push(SourceInfo {
                    path: r.clone(),
                    language: "kotlin".into(),
                    lines: count_lines(path),
                }),
                "so" => inv.native_libs.push(r.clone()),
                _ => {}
            }
        }

        if let Some(kind) = resource_kind(&r) {
            let name = r.clone();
            match kind {
                "layout" => inv.resources.layouts.push(name),
                "values" => inv.resources.values.push(name),
                "drawable" => inv.resources.drawables.push(name),
                "mipmap" => inv.resources.mipmaps.push(name),
                "xml" => inv.resources.xml.push(name),
                "raw" => inv.resources.raw.push(name),
                _ => inv.resources.others.push(name),
            }
        }
    }

    inv.modules.sort();
    inv.modules.dedup();
    inv.gradle_files.sort();
    inv.native_libs.sort();
    inv.sources.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(inv)
}

fn count_lines(path: &Path) -> usize {
    fs::read_to_string(path)
        .map(|s| s.lines().count())
        .unwrap_or(0)
}

/// `.../res/<kind>/...` -> Some(kind), normalized to the known bucket.
fn resource_kind(rel_path: &str) -> Option<&'static str> {
    let parts: Vec<&str> = rel_path.split('/').collect();
    let idx = parts.iter().position(|p| *p == "res")?;
    let kind = *parts.get(idx + 1)?;
    Some(if kind == "layout" {
        "layout"
    } else if kind == "values" {
        "values"
    } else if kind.starts_with("drawable") {
        "drawable"
    } else if kind.starts_with("mipmap") {
        "mipmap"
    } else if kind == "xml" {
        "xml"
    } else if kind == "raw" {
        "raw"
    } else {
        "other"
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_manifest_components() {
        let text = r#"<?xml version="1.0" encoding="utf-8"?>
<manifest xmlns:android="http://schemas.android.com/apk/res/android"
    package="com.example.sample">
  <uses-sdk android:minSdkVersion="24" android:targetSdkVersion="34" />
  <uses-permission android:name="android.permission.INTERNET" />
  <application>
    <activity android:name=".MainActivity" android:exported="true">
      <intent-filter>
        <action android:name="android.intent.action.MAIN" />
      </intent-filter>
    </activity>
    <service android:name="com.example.sample.SyncService" />
  </application>
</manifest>"#;
        let m = parse_manifest(text, "app/src/main/AndroidManifest.xml").unwrap();
        assert_eq!(m.package.as_deref(), Some("com.example.sample"));
        assert_eq!(m.min_sdk, Some(24));
        assert_eq!(m.target_sdk, Some(34));
        assert_eq!(m.permissions, vec!["android.permission.INTERNET"]);
        assert_eq!(m.components.len(), 2);
        assert_eq!(m.components[0].name, "com.example.sample.MainActivity");
        assert_eq!(m.components[0].exported, Some(true));
        assert_eq!(m.components[0].actions, vec!["android.intent.action.MAIN"]);
        assert_eq!(m.components[1].kind, "service");
    }

    #[test]
    fn recognizes_resources() {
        assert_eq!(
            resource_kind("app/src/main/res/layout/activity_main.xml"),
            Some("layout")
        );
        assert_eq!(
            resource_kind("app/src/main/res/values/strings.xml"),
            Some("values")
        );
        assert_eq!(
            resource_kind("app/src/main/res/drawable-xhdpi/ic.png"),
            Some("drawable")
        );
        assert_eq!(
            resource_kind("app/src/main/res/mipmap-anydpi-v26/ic.xml"),
            Some("mipmap")
        );
        assert_eq!(resource_kind("app/src/main/java/a/B.java"), None);
    }
}
