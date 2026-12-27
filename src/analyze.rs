//! Extract symbols and Android API usage from Java / Kotlin with tree-sitter.
use crate::model::*;
use anyhow::{Context, Result};
use std::fs;
use std::path::Path;
use tree_sitter::{Node, Parser};

const JAVA_CLASS_KINDS: &[&str] = &[
    "class_declaration",
    "interface_declaration",
    "enum_declaration",
    "record_declaration",
    "annotation_type_declaration",
];
const KOTLIN_CLASS_KINDS: &[&str] = &[
    "class_declaration",
    "interface_declaration",
    "object_declaration",
];
const JAVA_METHOD_KINDS: &[&str] = &["method_declaration", "constructor_declaration"];
const KOTLIN_METHOD_KINDS: &[&str] = &["function_declaration"];

fn text(node: Node<'_>, src: &str) -> String {
    src[node.byte_range()].trim().to_string()
}

fn walk<'a>(node: Node<'a>, f: &mut impl FnMut(Node<'a>)) {
    f(node);
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        walk(child, f);
    }
}

fn nodes_of_kind<'a>(root: Node<'a>, kinds: &[&str]) -> Vec<Node<'a>> {
    let mut out = Vec::new();
    walk(root, &mut |n| {
        if kinds.contains(&n.kind()) {
            out.push(n);
        }
    });
    out
}

fn line_of(node: Node<'_>) -> usize {
    node.start_position().row + 1
}

fn end_line_of(node: Node<'_>) -> usize {
    node.end_position().row + 1
}

fn find_child<'a>(owner: Node<'a>, kind: &str) -> Option<Node<'a>> {
    let mut cursor = owner.walk();
    let found = owner
        .children(&mut cursor)
        .find(|&child| child.kind() == kind);
    found
}

fn annotations_of(owner: Node<'_>, src: &str) -> Vec<String> {
    let mut out = Vec::new();
    let Some(mods) = find_child(owner, "modifiers") else {
        return out;
    };
    let mut cursor = mods.walk();
    for child in mods.children(&mut cursor) {
        if child.kind() == "annotation" || child.kind() == "marker_annotation" {
            out.push(normalize_annotation(&text(child, src)));
        }
    }
    out
}

fn split_top_level(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut cur = String::new();
    for ch in s.chars() {
        match ch {
            '<' | '(' | '[' | '{' => {
                depth += 1;
                cur.push(ch);
            }
            '>' | ')' | ']' | '}' => {
                depth -= 1;
                cur.push(ch);
            }
            ',' if depth == 0 => {
                out.push(cur.trim().to_string());
                cur.clear();
            }
            _ => cur.push(ch),
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur.trim().to_string());
    }
    out
}

fn normalize_annotation(raw: &str) -> String {
    let s = raw.trim_start_matches('@');
    s.split('(').next().unwrap_or(s).trim().to_string()
}

fn visibility_of(modifiers: &str) -> String {
    if modifiers.contains("public") {
        "public".into()
    } else if modifiers.contains("private") {
        "private".into()
    } else if modifiers.contains("protected") {
        "protected".into()
    } else {
        "package".into()
    }
}

fn modifiers_text(owner: Node<'_>, src: &str) -> String {
    find_child(owner, "modifiers")
        .map(|n| text(n, src))
        .unwrap_or_default()
}

fn java_params(node: Node<'_>, src: &str) -> Vec<String> {
    let Some(params) = node.child_by_field_name("parameters") else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut cursor = params.walk();
    for child in params.children(&mut cursor) {
        if child.kind() == "formal_parameter" || child.kind() == "spread_parameter" {
            out.push(text(child, src).replace('\n', " "));
        }
    }
    out
}

fn java_type(node: Node<'_>, field: &str, src: &str) -> Option<String> {
    node.child_by_field_name(field).map(|n| text(n, src))
}

fn split_type_list(raw: &str, keyword: &str) -> Vec<String> {
    let s = raw.trim();
    let s = s.strip_prefix(keyword).unwrap_or(s).trim();
    s.split(',')
        .map(|p| p.trim().to_string())
        .filter(|p| !p.is_empty())
        .collect()
}

fn java_class_info(node: Node<'_>, src: &str) -> ClassInfo {
    let name = node
        .child_by_field_name("name")
        .map(|n| text(n, src))
        .unwrap_or_else(|| "<anonymous>".into());
    let extends = node
        .child_by_field_name("superclass")
        .map(|n| text(n, src))
        .and_then(|s| s.strip_prefix("extends").map(|x| x.trim().to_string()))
        .filter(|s| !s.is_empty());
    let implements = node
        .child_by_field_name("interfaces")
        .map(|n| split_type_list(&text(n, src), "implements"))
        .unwrap_or_default();
    let annotations = annotations_of(node, src);
    ClassInfo {
        name,
        kind: match node.kind() {
            "interface_declaration" => "interface".into(),
            "enum_declaration" => "enum".into(),
            "record_declaration" => "record".into(),
            "annotation_type_declaration" => "annotation".into(),
            _ => "class".into(),
        },
        extends,
        implements,
        annotations,
        methods: Vec::new(),
        fields: Vec::new(),
        start_line: line_of(node),
        end_line: end_line_of(node),
    }
}

fn java_method_info(node: Node<'_>, src: &str) -> MethodInfo {
    let modifiers = modifiers_text(node, src);
    let name = if node.kind() == "constructor_declaration" {
        "<init>".to_string()
    } else {
        node.child_by_field_name("name")
            .map(|n| text(n, src))
            .unwrap_or_else(|| "<anonymous>".into())
    };
    MethodInfo {
        name,
        visibility: visibility_of(&modifiers),
        params: java_params(node, src),
        returns: java_type(node, "type", src),
        is_static: modifiers.contains("static"),
        is_native: modifiers.contains("native"),
        is_abstract: modifiers.contains("abstract"),
        annotations: annotations_of(node, src),
        start_line: line_of(node),
        end_line: end_line_of(node),
    }
}

fn java_field_infos(node: Node<'_>, src: &str) -> Vec<FieldInfo> {
    let modifiers = modifiers_text(node, src);
    let ty = java_type(node, "type", src).unwrap_or_else(|| "Object".into());
    let mut out = Vec::new();
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if child.kind() == "variable_declarator" {
            if let Some(name) = child.child_by_field_name("name") {
                out.push(FieldInfo {
                    name: text(name, src),
                    ty: ty.clone(),
                    visibility: visibility_of(&modifiers),
                    is_static: modifiers.contains("static"),
                    annotations: annotations_of(node, src),
                });
            }
        }
    }
    out
}

fn owner_class<'a>(classes: &'a [(Node<'a>, usize, usize)], node: Node<'_>) -> Option<usize> {
    let start = node.start_byte();
    let end = node.end_byte();
    let mut best: Option<(usize, usize)> = None;
    for (i, (_c, cs, ce)) in classes.iter().enumerate() {
        if *cs <= start && end <= *ce {
            let span = ce - cs;
            if best.map(|(_, b)| span < b).unwrap_or(true) {
                best = Some((i, span));
            }
        }
    }
    best.map(|(i, _)| i)
}

fn analyze_java(src: &str, root: Node<'_>) -> (Option<String>, Vec<String>, Vec<ClassInfo>) {
    let mut package = None;
    let mut imports = Vec::new();
    for node in nodes_of_kind(root, &["package_declaration", "import_declaration"]) {
        let t = text(node, src);
        if node.kind() == "package_declaration" {
            package = Some(
                t.trim_start_matches("package")
                    .trim_end_matches(';')
                    .trim()
                    .to_string(),
            );
        } else {
            let imp = t
                .trim_start_matches("import")
                .trim()
                .trim_start_matches("static")
                .trim()
                .trim_end_matches(';')
                .trim()
                .to_string();
            if !imp.is_empty() {
                imports.push(imp);
            }
        }
    }

    let class_nodes = nodes_of_kind(root, JAVA_CLASS_KINDS);
    let ranges: Vec<(Node<'_>, usize, usize)> = class_nodes
        .iter()
        .map(|n| (*n, n.start_byte(), n.end_byte()))
        .collect();
    let mut classes: Vec<ClassInfo> = class_nodes
        .iter()
        .map(|n| java_class_info(*n, src))
        .collect();

    for m in nodes_of_kind(root, JAVA_METHOD_KINDS) {
        if let Some(ci) = owner_class(&ranges, m) {
            classes[ci].methods.push(java_method_info(m, src));
        }
    }
    for f in nodes_of_kind(root, &["field_declaration"]) {
        if let Some(ci) = owner_class(&ranges, f) {
            classes[ci].fields.extend(java_field_infos(f, src));
        }
    }
    (package, imports, classes)
}

// ---------------- Kotlin ----------------

fn kotlin_class_name(node: Node<'_>, src: &str) -> String {
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if child.kind() == "type_identifier" {
            return text(child, src);
        }
    }
    "<anonymous>".into()
}

fn kotlin_supertypes(node: Node<'_>, src: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if child.kind() == "delegation_specifier" {
            let raw = text(child, src);
            for part in split_top_level(&raw) {
                let p = part.trim().trim_start_matches(':').trim();
                if !p.is_empty() {
                    out.push(p.to_string());
                }
            }
        }
    }
    out
}

fn kotlin_annotations(owner: Node<'_>, src: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cursor = owner.walk();
    for child in owner.children(&mut cursor) {
        if child.kind() == "modifiers" {
            let mut mc = child.walk();
            for m in child.children(&mut mc) {
                if m.kind() == "annotation" {
                    out.push(normalize_annotation(&text(m, src)));
                }
            }
        }
    }
    out
}

fn kotlin_modifiers(owner: Node<'_>, src: &str) -> String {
    let mut cursor = owner.walk();
    for child in owner.children(&mut cursor) {
        if child.kind() == "modifiers" {
            return text(child, src);
        }
    }
    String::new()
}

fn kotlin_params(node: Node<'_>, src: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if child.kind() == "function_value_parameters" {
            let raw = text(child, src);
            let inner = raw.trim_start_matches('(').trim_end_matches(')');
            for part in split_top_level(inner) {
                let p = part.split('=').next().unwrap_or(&part).trim();
                if !p.is_empty() {
                    out.push(p.to_string());
                }
            }
        }
    }
    out
}

fn kotlin_return_type(node: Node<'_>, src: &str) -> Option<String> {
    let mut seen_params = false;
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if child.kind() == "function_value_parameters" {
            seen_params = true;
            continue;
        }
        if seen_params {
            if child.kind() == "function_body" || child.kind() == "modifiers" {
                return None;
            }
            let t = text(child, src);
            if t.is_empty() || t == ":" {
                continue;
            }
            if t == "=" {
                return None;
            }
            return Some(t);
        }
    }
    None
}

fn kotlin_method_info(node: Node<'_>, src: &str) -> MethodInfo {
    let modifiers = kotlin_modifiers(node, src);
    let mut name = "<anonymous>".to_string();
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if child.kind() == "simple_identifier" {
            name = text(child, src);
            break;
        }
    }
    MethodInfo {
        name,
        visibility: visibility_of(&modifiers),
        params: kotlin_params(node, src),
        returns: kotlin_return_type(node, src),
        is_static: modifiers.contains("companion") || modifiers.contains("object"),
        is_native: modifiers.contains("external") || modifiers.contains("native"),
        is_abstract: modifiers.contains("abstract"),
        annotations: kotlin_annotations(node, src),
        start_line: line_of(node),
        end_line: end_line_of(node),
    }
}

fn first_descendant<'a>(node: Node<'a>, kind: &str) -> Option<Node<'a>> {
    if node.kind() == kind {
        return Some(node);
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if let Some(found) = first_descendant(child, kind) {
            return Some(found);
        }
    }
    None
}

fn infer_kotlin_type(src: &str) -> String {
    for (call, rust) in [
        ("mutableListOf<", "Vec"),
        ("listOf<", "Vec"),
        ("mutableMapOf<", "HashMap"),
        ("mapOf<", "HashMap"),
        ("mutableSetOf<", "HashSet"),
        ("setOf<", "HashSet"),
    ] {
        if let Some(idx) = src.find(call) {
            let rest = &src[idx + call.len()..];
            if let Some(end) = rest.find('>') {
                return format!("{}<{}>", rust, rest[..end].trim());
            }
        }
    }
    "Any".to_string()
}

fn kotlin_field_info(node: Node<'_>, src: &str) -> Option<FieldInfo> {
    let modifiers = kotlin_modifiers(node, src);
    let mut name = None;
    let mut ty = None;
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if child.kind() == "variable_declaration" {
            if let Some(id) = first_descendant(child, "simple_identifier") {
                name = Some(text(id, src));
            }
        }
        if matches!(
            child.kind(),
            "type_identifier" | "nullable_type" | "not_nullable_type" | "user_type"
        ) {
            ty = Some(text(child, src));
        }
    }
    let name = name?;
    let ty = ty.unwrap_or_else(|| infer_kotlin_type(&text(node, src)));
    Some(FieldInfo {
        name,
        ty,
        visibility: visibility_of(&modifiers),
        is_static: modifiers.contains("companion") || modifiers.contains("object"),
        annotations: kotlin_annotations(node, src),
    })
}

fn kotlin_primary_fields(class_node: Node<'_>, src: &str) -> Vec<FieldInfo> {
    let mut out = Vec::new();
    let Some(ctor) = find_child(class_node, "primary_constructor") else {
        return out;
    };
    let mut cursor = ctor.walk();
    for child in ctor.children(&mut cursor) {
        if child.kind() != "class_parameter" {
            continue;
        }
        let raw = text(child, src);
        let Some(id) = first_descendant(child, "simple_identifier") else {
            continue;
        };
        let ty = first_descendant(child, "user_type")
            .map(|n| text(n, src))
            .or_else(|| first_descendant(child, "type_identifier").map(|n| text(n, src)))
            .unwrap_or_else(|| "Any".into());
        let visibility = if raw.contains("private") {
            "private"
        } else if raw.contains("protected") {
            "protected"
        } else {
            "public"
        };
        out.push(FieldInfo {
            name: text(id, src),
            ty,
            visibility: visibility.into(),
            is_static: false,
            annotations: Vec::new(),
        });
    }
    out
}

fn analyze_kotlin(src: &str, root: Node<'_>) -> (Option<String>, Vec<String>, Vec<ClassInfo>) {
    let mut package = None;
    let mut imports = Vec::new();
    for node in nodes_of_kind(root, &["package_header", "import_header"]) {
        let t = text(node, src);
        if node.kind() == "package_header" {
            package = Some(t.trim_start_matches("package").trim().to_string());
        } else {
            let mut imp = t.trim_start_matches("import").trim().to_string();
            if let Some((left, _)) = imp.split_once(" as ") {
                imp = left.trim().to_string();
            }
            if !imp.is_empty() {
                imports.push(imp);
            }
        }
    }

    let class_nodes = nodes_of_kind(root, KOTLIN_CLASS_KINDS);
    let ranges: Vec<(Node<'_>, usize, usize)> = class_nodes
        .iter()
        .map(|n| (*n, n.start_byte(), n.end_byte()))
        .collect();
    let mut classes: Vec<ClassInfo> = class_nodes
        .iter()
        .map(|n| {
            let supertypes = kotlin_supertypes(*n, src);
            let mut iter = supertypes.into_iter();
            ClassInfo {
                name: kotlin_class_name(*n, src),
                kind: match n.kind() {
                    "interface_declaration" => "interface".into(),
                    "object_declaration" => "object".into(),
                    _ => "class".into(),
                },
                extends: iter.next(),
                implements: iter.collect(),
                annotations: kotlin_annotations(*n, src),
                methods: Vec::new(),
                fields: kotlin_primary_fields(*n, src),
                start_line: line_of(*n),
                end_line: end_line_of(*n),
            }
        })
        .collect();

    for m in nodes_of_kind(root, KOTLIN_METHOD_KINDS) {
        if let Some(ci) = owner_class(&ranges, m) {
            classes[ci].methods.push(kotlin_method_info(m, src));
        }
    }
    for f in nodes_of_kind(root, &["property_declaration"]) {
        if let Some(ci) = owner_class(&ranges, f) {
            if let Some(fi) = kotlin_field_info(f, src) {
                classes[ci].fields.push(fi);
            }
        }
    }
    (package, imports, classes)
}

pub fn analyze_source(src: &str, path: &str, language: &str) -> Result<SourceAnalysis> {
    let mut parser = Parser::new();
    let lang = match language {
        "java" => tree_sitter_java::language(),
        "kotlin" => tree_sitter_kotlin::language(),
        other => anyhow::bail!("unsupported language: {}", other),
    };
    parser
        .set_language(&lang)
        .context("set tree-sitter language")?;
    let tree = parser.parse(src, None).context("parse source")?;
    let root = tree.root_node();

    let (package, imports, classes) = match language {
        "java" => analyze_java(src, root),
        _ => analyze_kotlin(src, root),
    };

    let android_apis: Vec<String> = {
        let mut v: Vec<String> = imports
            .iter()
            .filter(|i| is_android_import(i))
            .map(|i| i.trim_end_matches(".*").to_string())
            .collect();
        v.sort();
        v.dedup();
        v
    };

    let uses_jni = classes
        .iter()
        .flat_map(|c| c.methods.iter())
        .any(|m| m.is_native)
        || src.contains("System.loadLibrary")
        || src.contains("loadLibrary(");
    let uses_reflection = src.contains("Class.forName")
        || src.contains("getDeclaredMethod")
        || src.contains("getDeclaredField")
        || src.contains("setAccessible");
    let uses_coroutines = imports.iter().any(|i| i.starts_with("kotlinx.coroutines"))
        || src.contains("suspend fun")
        || src.contains("CoroutineScope");

    Ok(SourceAnalysis {
        path: path.to_string(),
        language: language.to_string(),
        package,
        imports,
        classes,
        android_apis,
        uses_jni,
        uses_reflection,
        uses_coroutines,
        line_count: src.lines().count(),
    })
}

pub fn is_android_import(imp: &str) -> bool {
    imp.starts_with("android.")
        || imp.starts_with("androidx.")
        || imp.starts_with("com.google.android.")
        || imp.starts_with("com.android.")
        || imp.starts_with("dalvik.")
}

pub fn analyze_file(root: &Path, rel_path: &str, language: &str) -> Result<SourceAnalysis> {
    let path = root.join(rel_path);
    let src = fs::read_to_string(&path).with_context(|| format!("read {}", path.display()))?;
    analyze_source(&src, rel_path, language)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn java_symbols() {
        let src = r#"
package com.example.sample;

import android.app.Activity;
import android.util.Log;

public class MainActivity extends Activity {
    private static final String TAG = "Main";
    private int counter;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        Log.i(TAG, "created");
    }

    public int add(int a, int b) { return a + b; }
}
"#;
        let a = analyze_source(src, "MainActivity.java", "java").unwrap();
        assert_eq!(a.package.as_deref(), Some("com.example.sample"));
        assert_eq!(a.classes.len(), 1);
        let c = &a.classes[0];
        assert_eq!(c.name, "MainActivity");
        assert_eq!(c.extends.as_deref(), Some("Activity"));
        assert_eq!(c.methods.len(), 2);
        assert_eq!(c.fields.len(), 2);
        assert_eq!(c.methods[0].name, "onCreate");
        assert!(c.methods[0].annotations.contains(&"Override".to_string()));
        assert_eq!(a.android_apis.len(), 2);
    }

    #[test]
    fn kotlin_symbols() {
        let src = r#"
package com.example.sample

import androidx.lifecycle.ViewModel

data class User(val id: Long, val name: String)

class UserViewModel : ViewModel() {
    private var count: Int = 0
    fun add(a: Int, b: Int): Int { return a + b }
    suspend fun load(id: Long): User { return User(id, "x") }
}
"#;
        let a = analyze_source(src, "UserViewModel.kt", "kotlin").unwrap();
        assert_eq!(a.package.as_deref(), Some("com.example.sample"));
        assert!(a.classes.iter().any(|c| c.name == "User"));
        let vm = a
            .classes
            .iter()
            .find(|c| c.name == "UserViewModel")
            .unwrap();
        assert_eq!(vm.methods.len(), 2);
        assert_eq!(vm.methods[0].name, "add");
        assert_eq!(vm.methods[0].returns.as_deref(), Some("Int"));
        assert!(a.uses_coroutines);
    }

    #[test]
    fn kotlin_expression_body_return_type() {
        let src = r#"
class X {
    fun explicit(): Int = 1
    fun inferred() = 2
}
"#;
        let a = analyze_source(src, "X.kt", "kotlin").unwrap();
        let x = &a.classes[0];
        let explicit = x.methods.iter().find(|m| m.name == "explicit").unwrap();
        assert_eq!(explicit.returns.as_deref(), Some("Int"));
        let inferred = x.methods.iter().find(|m| m.name == "inferred").unwrap();
        assert_eq!(inferred.returns, None);
    }
}
