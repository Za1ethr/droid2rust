//! Generate a Cargo workspace skeleton and migration docs from a plan.
use crate::config::Config;
use crate::model::*;
use crate::plan::to_snake_case;
use anyhow::Result;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;

const RUST_KEYWORDS: &[&str] = &[
    "as", "break", "const", "continue", "crate", "else", "enum", "extern", "false", "fn", "for",
    "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return",
    "self", "Self", "static", "struct", "super", "trait", "true", "type", "unsafe", "use", "where",
    "while", "async", "await", "dyn", "abstract", "become", "box", "do", "final", "macro",
    "override", "priv", "typeof", "unsized", "virtual", "yield", "try",
];

fn safe_ident(s: &str) -> String {
    let s = to_snake_case(s);
    if RUST_KEYWORDS.contains(&s.as_str()) {
        format!("{}_", s)
    } else if s.is_empty() {
        "unnamed".into()
    } else {
        s
    }
}

pub fn rust_type(raw: &str) -> String {
    rust_type_with(raw, &HashSet::new())
}

pub fn rust_type_with(raw: &str, known: &HashSet<String>) -> String {
    let t = raw.trim();
    if let Some(inner) = t.strip_suffix('?') {
        return format!("Option<{}>", rust_type_with(inner, known));
    }
    if let Some(inner) = t.strip_suffix("[]") {
        return format!("Vec<{}>", rust_type_with(inner, known));
    }
    if let Some(lt) = t.find('<') {
        if t.ends_with('>') {
            let outer = t[..lt].trim();
            let inner = &t[lt + 1..t.len() - 1];
            let args: Vec<String> = split_generic_args(inner)
                .into_iter()
                .map(|a| rust_type_with(&a, known))
                .collect();
            let outer_simple = outer.rsplit('.').next().unwrap_or(outer);
            return match outer_simple {
                "List" | "ArrayList" | "MutableList" | "LinkedList" | "Collection" | "Array" => {
                    format!(
                        "Vec<{}>",
                        args.first().cloned().unwrap_or_else(|| "()".into())
                    )
                }
                "Set" | "HashSet" | "MutableSet" => {
                    format!(
                        "HashSet<{}>",
                        args.first().cloned().unwrap_or_else(|| "()".into())
                    )
                }
                "Map" | "HashMap" | "MutableMap" => format!(
                    "HashMap<{}, {}>",
                    args.first().cloned().unwrap_or_else(|| "()".into()),
                    args.get(1).cloned().unwrap_or_else(|| "()".into())
                ),
                "Optional" => {
                    format!(
                        "Option<{}>",
                        args.first().cloned().unwrap_or_else(|| "()".into())
                    )
                }
                "Result" => format!(
                    "Result<{}, String>",
                    args.first().cloned().unwrap_or_else(|| "()".into())
                ),
                "Pair" => format!(
                    "({}, {})",
                    args.first().cloned().unwrap_or_else(|| "()".into()),
                    args.get(1).cloned().unwrap_or_else(|| "()".into())
                ),
                "Triple" => format!(
                    "({}, {}, {})",
                    args.first().cloned().unwrap_or_else(|| "()".into()),
                    args.get(1).cloned().unwrap_or_else(|| "()".into()),
                    args.get(2).cloned().unwrap_or_else(|| "()".into())
                ),
                // Unknown generic type: fall back to an owned string so the
                // skeleton still compiles. The original type is kept in the
                // task's source/symbols section.
                _ => "String".to_string(),
            };
        }
    }
    let simple = t.rsplit('.').next().unwrap_or(t);
    match simple {
        "String" | "CharSequence" | "StringBuilder" => "String".into(),
        "int" | "Integer" | "Int" => "i32".into(),
        "long" | "Long" => "i64".into(),
        "short" | "Short" => "i16".into(),
        "byte" | "Byte" => "i8".into(),
        "float" | "Float" => "f32".into(),
        "double" | "Double" => "f64".into(),
        "boolean" | "Boolean" => "bool".into(),
        "char" | "Char" => "char".into(),
        "void" | "Unit" => "()".into(),
        "Object" | "Any" | "Nothing" => "String".into(),
        "LongArray" => "Vec<i64>".into(),
        "IntArray" => "Vec<i32>".into(),
        "ByteArray" => "Vec<i8>".into(),
        "FloatArray" => "Vec<f32>".into(),
        "DoubleArray" => "Vec<f64>".into(),
        "BooleanArray" => "Vec<bool>".into(),
        other if known.contains(other) => other.into(),
        _ => "String".into(),
    }
}

fn map_type(raw: &str, known: &HashSet<String>, type_map: &HashMap<String, String>) -> String {
    let t = raw.trim();
    if let Some(v) = type_map.get(t) {
        return v.clone();
    }
    let simple = t.rsplit('.').next().unwrap_or(t);
    if let Some(v) = type_map.get(simple) {
        return v.clone();
    }
    rust_type_with(t, known)
}

fn split_generic_args(inner: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut cur = String::new();
    for ch in inner.chars() {
        match ch {
            '<' => {
                depth += 1;
                cur.push(ch);
            }
            '>' => {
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

fn parse_param(
    raw: &str,
    known: &HashSet<String>,
    type_map: &HashMap<String, String>,
) -> (String, String) {
    let s = raw.trim().trim_start_matches("final ").trim();
    if let Some((name, ty)) = s.split_once(':') {
        // Kotlin: `name: Type`
        let n = name.split_whitespace().last().unwrap_or("arg");
        let t = ty.trim().split('=').next().unwrap_or(ty).trim();
        return (safe_ident(n), map_type(t, known, type_map));
    }
    // Java: `Type name`
    let parts: Vec<&str> = s.split_whitespace().collect();
    if parts.len() >= 2 {
        let n = parts.last().unwrap();
        let t = parts[..parts.len() - 1].join(" ");
        (safe_ident(n), map_type(&t, known, type_map))
    } else {
        ("arg".into(), map_type(s, known, type_map))
    }
}

fn jni_escape(s: &str) -> String {
    s.replace('_', "_1").replace(['.', '/'], "_")
}

fn jni_symbol(package: Option<&str>, class: &str, method: &str) -> String {
    let pkg = package.unwrap_or("");
    if pkg.is_empty() {
        format!("Java_{}_{}", jni_escape(class), jni_escape(method))
    } else {
        format!(
            "Java_{}_{}_{}",
            jni_escape(pkg),
            jni_escape(class),
            jni_escape(method)
        )
    }
}

fn module_for(plan: &FilePlan, used: &mut HashMap<String, usize>) -> String {
    let base = safe_ident(&plan.suggested_module);
    let n = used.entry(base.clone()).or_insert(0);
    *n += 1;
    if *n == 1 {
        base
    } else {
        format!("{}_{}", base, n)
    }
}

fn write_domain_module(
    path: &Path,
    fp: &FilePlan,
    a: Option<&SourceAnalysis>,
    known: &HashSet<String>,
    imports: &[(String, String)],
    type_map: &HashMap<String, String>,
) -> Result<()> {
    let mut out = String::new();
    out.push_str("#![allow(dead_code, unused_variables, unused_imports)]\n");
    out.push_str(&format!(
        "//! Translated from `{}` ({}).\n",
        fp.path, fp.language
    ));
    out.push_str("//! TODO: replace `todo!()` bodies with the translated logic.\n\n");
    for (ty, module) in imports {
        out.push_str(&format!("use crate::{}::{};\n", module, ty));
    }
    if !imports.is_empty() {
        out.push('\n');
    }
    if let Some(a) = a {
        for c in &a.classes {
            out.push_str(&format!("pub struct {} {{\n", c.name));
            let mut seen_fields: HashSet<String> = HashSet::new();
            for f in &c.fields {
                let name = safe_ident(&f.name);
                if !seen_fields.insert(name.clone()) {
                    continue;
                }
                out.push_str(&format!(
                    "    pub {}: {},\n",
                    name,
                    map_type(&f.ty, known, type_map)
                ));
            }
            out.push_str("}\n\n");

            let methods: Vec<&MethodInfo> =
                c.methods.iter().filter(|m| m.name != "<init>").collect();
            let mut used_names: HashSet<String> = HashSet::new();
            let mut names: Vec<String> = Vec::new();
            for m in &methods {
                let base = safe_ident(&m.name);
                let mut name = base.clone();
                let mut i = 2;
                while used_names.contains(&name) {
                    name = format!("{}_{}", base, i);
                    i += 1;
                }
                used_names.insert(name.clone());
                names.push(name);
            }
            if !methods.is_empty() {
                out.push_str(&format!("impl {} {{\n", c.name));
                for (m, name) in methods.iter().zip(names.iter()) {
                    let mut params: Vec<String> = Vec::new();
                    if !m.is_static {
                        params.push("&self".to_string());
                    }
                    for p in &m.params {
                        let (n, t) = parse_param(p, known, type_map);
                        params.push(format!("{}: {}", n, t));
                    }
                    let ret = m
                        .returns
                        .as_deref()
                        .map(|t| map_type(t, known, type_map))
                        .unwrap_or_else(|| "()".into());
                    let arrow = if ret == "()" {
                        String::new()
                    } else {
                        format!(" -> {}", ret)
                    };
                    out.push_str(&format!(
                        "    pub fn {}({}){} {{\n        todo!(\"translate {}.{}.{}\")\n    }}\n",
                        name,
                        params.join(", "),
                        arrow,
                        fp.path,
                        c.name,
                        m.name
                    ));
                }
                out.push_str("}\n\n");
            }
        }
    }
    fs::write(path, out)?;
    Ok(())
}

fn write_bridge_module(path: &Path, fp: &FilePlan, a: Option<&SourceAnalysis>) -> Result<()> {
    let mut out = String::new();
    out.push_str("#![allow(dead_code, unused_variables)]\n");
    out.push_str(&format!(
        "//! Android bridge for `{}` ({}, {}).\n",
        fp.path, fp.language, fp.classification
    ));
    out.push_str("//! Keep the Android side in Java/Kotlin; expose narrow JNI functions here.\n\n");
    if let Some(a) = a {
        for c in &a.classes {
            for m in &c.methods {
                if m.is_native {
                    let sym = jni_symbol(a.package.as_deref(), &c.name, &m.name);
                    out.push_str(&format!(
                        "#[no_mangle]\npub extern \"system\" fn {}(_env: *mut core::ffi::c_void, _class: *mut core::ffi::c_void) -> *mut core::ffi::c_void {{\n    // TODO: JNI signature for {}.{}({})\n    core::ptr::null_mut()\n}}\n\n",
                        sym,
                        c.name,
                        m.name,
                        m.params.join(", ")
                    ));
                }
            }
        }
    }
    fs::write(path, out)?;
    Ok(())
}

pub fn write_rust_workspace(root: &Path, plan: &MigrationPlan, out_dir: &Path) -> Result<()> {
    write_rust_workspace_with(root, plan, out_dir, &Config::default())
}

pub fn write_rust_workspace_with(
    _root: &Path,
    plan: &MigrationPlan,
    out_dir: &Path,
    config: &Config,
) -> Result<()> {
    let ws = out_dir.join("rust");
    let domain_src = ws.join("crates/domain/src");
    let bridge_src = ws.join("crates/android-bridge/src");
    fs::create_dir_all(&domain_src)?;
    fs::create_dir_all(&bridge_src)?;

    fs::write(
        ws.join("Cargo.toml"),
        "[workspace]\nmembers = [\"crates/domain\", \"crates/android-bridge\"]\nresolver = \"2\"\n",
    )?;
    fs::write(
        ws.join("crates/domain/Cargo.toml"),
        "[package]\nname = \"domain\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\n",
    )?;
    fs::write(
        ws.join("crates/android-bridge/Cargo.toml"),
        "[package]\nname = \"android-bridge\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[lib]\ncrate-type = [\"cdylib\", \"staticlib\"]\n\n[dependencies]\n",
    )?;

    let mut used_domain = HashMap::new();
    let mut used_bridge = HashMap::new();
    let mut domain_plans: Vec<(&FilePlan, Option<&SourceAnalysis>, String)> = Vec::new();
    let mut bridge_plans: Vec<(&FilePlan, Option<&SourceAnalysis>, String)> = Vec::new();
    let mut class_to_module: HashMap<String, String> = HashMap::new();

    for fp in &plan.files {
        let analysis = plan.analyses.iter().find(|a| a.path == fp.path);
        if fp.suggested_crate == "domain" {
            let m = module_for(fp, &mut used_domain);
            if let Some(a) = analysis {
                for c in &a.classes {
                    class_to_module
                        .entry(c.name.clone())
                        .or_insert_with(|| m.clone());
                }
            }
            domain_plans.push((fp, analysis, m));
        } else {
            let m = module_for(fp, &mut used_bridge);
            bridge_plans.push((fp, analysis, m));
        }
    }

    let known: HashSet<String> = class_to_module.keys().cloned().collect();

    let mut task_map: HashMap<String, String> = HashMap::new();
    let mut domain_mods = Vec::new();
    for (fp, analysis, m) in &domain_plans {
        let own: HashSet<String> = analysis
            .map(|a| a.classes.iter().map(|c| c.name.clone()).collect())
            .unwrap_or_default();
        let mut imports: Vec<(String, String)> = class_to_module
            .iter()
            .filter(|(ty, other)| !own.contains(*ty) && *other != m)
            .map(|(ty, other)| (ty.clone(), other.clone()))
            .collect();
        imports.sort();
        imports.dedup();
        task_map.insert(format!("crates/domain/src/{}.rs", m), fp.path.clone());
        write_domain_module(
            &domain_src.join(format!("{}.rs", m)),
            fp,
            *analysis,
            &known,
            &imports,
            &config.type_map,
        )?;
        domain_mods.push(m.clone());
    }

    let mut bridge_mods = Vec::new();
    for (fp, analysis, m) in &bridge_plans {
        task_map.insert(
            format!("crates/android-bridge/src/{}.rs", m),
            fp.path.clone(),
        );
        write_bridge_module(&bridge_src.join(format!("{}.rs", m)), fp, *analysis)?;
        bridge_mods.push(m.clone());
    }

    fs::write(
        ws.join("task-map.json"),
        serde_json::to_string_pretty(&task_map)?,
    )?;

    let mut lib = String::new();
    for m in &domain_mods {
        lib.push_str(&format!("pub mod {};\n", m));
    }
    fs::write(domain_src.join("lib.rs"), lib)?;

    let mut lib = String::new();
    for m in &bridge_mods {
        lib.push_str(&format!("pub mod {};\n", m));
    }
    fs::write(bridge_src.join("lib.rs"), lib)?;

    write_docs(&ws, plan)?;
    Ok(())
}

const API_MAPPING: &str = r#"# Android → Rust mapping (starter)

| Android / Java | Rust | Notes |
|---|---|---|
| `String` / `CharSequence` | `String` / `&str` | Use `&str` for borrowed parameters. |
| `int` / `Integer` | `i32` | |
| `long` / `Long` | `i64` | |
| `float` / `Float` | `f32` | |
| `double` / `Double` | `f64` | |
| `boolean` / `Boolean` | `bool` | |
| `List<T>` | `Vec<T>` | |
| `Map<K,V>` | `HashMap<K,V>` | |
| `Set<T>` | `HashSet<T>` | |
| `Optional<T>` | `Option<T>` | |
| `T[]` | `Vec<T>` | |
| `null` | `None` | |
| `throw` / checked exceptions | `Result<T, E>` | Define a project error enum. |
| `SharedPreferences` | `serde` + file / `directories` | Keep Android storage on the Java side. |
| `Log` | `log` / `tracing` | |
| `Handler` / `AsyncTask` | `tokio` / `std::thread` | |
| `JSONObject` | `serde_json` | |
| `HttpURLConnection` / `OkHttp` | `reqwest` | |
| `SQLiteDatabase` | `rusqlite` | |
| `JNI` | `jni` crate | Keep the Java class/method names stable. |

Rules of thumb:

- Translate pure logic first; keep Android framework classes as a thin bridge.
- Prefer owned types at API boundaries; borrow internally.
- Replace `null` with `Option`, exceptions with `Result`.
- Keep file/class names in comments so the mapping back to Android is obvious.
"#;

fn write_docs(ws: &Path, plan: &MigrationPlan) -> Result<()> {
    let mut md = String::new();
    md.push_str("# Migration plan\n\n");
    md.push_str(&format!("Generated by `{}`.\n\n", plan.generated_by));
    md.push_str("## Summary\n\n");
    md.push_str(&format!(
        "- files: {}\n- pure: {}\n- logic: {}\n- ui: {}\n- platform: {}\n- native: {}\n- unsupported: {}\n\n",
        plan.stats.total,
        plan.stats.pure,
        plan.stats.logic,
        plan.stats.ui,
        plan.stats.platform,
        plan.stats.native,
        plan.stats.unsupported
    ));
    md.push_str("## Files\n\n| File | Language | Class | Risk | Target |\n|---|---|---|---|---|\n");
    for f in &plan.files {
        md.push_str(&format!(
            "| `{}` | {} | {} | {} | `{}::{}` |\n",
            f.path, f.language, f.classification, f.risk, f.suggested_crate, f.suggested_module
        ));
    }
    fs::write(ws.join("MIGRATION_PLAN.md"), md)?;
    fs::write(ws.join("API_MAPPING.md"), API_MAPPING)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_types() {
        assert_eq!(rust_type("int"), "i32");
        assert_eq!(rust_type("String"), "String");
        assert_eq!(rust_type("List<String>"), "Vec<String>");
        assert_eq!(rust_type("Map<String, Integer>"), "HashMap<String, i32>");
        assert_eq!(rust_type("String?"), "Option<String>");
        assert_eq!(rust_type("byte[]"), "Vec<i8>");
        assert_eq!(rust_type("void"), "()");
    }

    #[test]
    fn parses_params() {
        let known = HashSet::new();
        let tm = HashMap::new();
        assert_eq!(
            parse_param("int a", &known, &tm),
            ("a".into(), "i32".into())
        );
        assert_eq!(
            parse_param("String name", &known, &tm),
            ("name".into(), "String".into())
        );
        assert_eq!(
            parse_param("id: Long", &known, &tm),
            ("id".into(), "i64".into())
        );
    }

    #[test]
    fn jni_names() {
        assert_eq!(
            jni_symbol(Some("com.example.sample"), "NativeBridge", "add"),
            "Java_com_example_sample_NativeBridge_add"
        );
    }
}
