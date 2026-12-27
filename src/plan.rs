//! Build a migration plan: classify files, estimate risk, order by dependency.
use crate::analyze;
use crate::config::Config;
use crate::model::*;
use anyhow::Result;
use std::collections::{BTreeSet, HashMap};
use std::path::Path;

const UI_BASES: &[&str] = &[
    "Activity",
    "Fragment",
    "Service",
    "View",
    "Application",
    "ContentProvider",
    "BroadcastReceiver",
    "AppWidgetProvider",
    "Worker",
    "ViewModel",
    "Composable",
];

pub fn classify(a: &SourceAnalysis) -> (String, String, Vec<String>) {
    let mut reasons = Vec::new();
    let is_ui = a.classes.iter().any(|c| {
        let base_match = |s: &String| UI_BASES.iter().any(|u| s.ends_with(u));
        c.extends.as_ref().map(base_match).unwrap_or(false) || c.implements.iter().any(base_match)
    }) || a.android_apis.iter().any(|i| {
        i.starts_with("androidx.compose") || i.starts_with("androidx.lifecycle.ViewModel")
    });

    let risk = if a.uses_reflection || a.android_apis.len() > 20 {
        "high"
    } else if !a.android_apis.is_empty() || a.uses_jni {
        "medium"
    } else {
        "low"
    };

    if a.uses_jni {
        reasons.push("JNI / native method or System.loadLibrary".into());
        return ("native".into(), "high".into(), reasons);
    }
    if is_ui {
        reasons.push("extends or uses an Android UI/lifecycle type".into());
        return ("ui".into(), risk.into(), reasons);
    }
    if !a.android_apis.is_empty() {
        reasons.push(format!("uses {} Android API imports", a.android_apis.len()));
        return ("platform".into(), risk.into(), reasons);
    }
    if a.uses_reflection {
        reasons.push("reflection (Class.forName / getDeclaredMethod / setAccessible)".into());
        return ("unsupported".into(), "high".into(), reasons);
    }
    if a.uses_coroutines {
        reasons.push("coroutines / async code".into());
        return ("logic".into(), risk.into(), reasons);
    }
    reasons.push("no Android imports and no native/reflection use".into());
    ("pure".into(), risk.into(), reasons)
}

pub fn to_snake_case(name: &str) -> String {
    let mut out = String::new();
    for (i, ch) in name.chars().enumerate() {
        if ch.is_uppercase() {
            if i > 0 && !out.ends_with('_') {
                out.push('_');
            }
            out.push(ch.to_ascii_lowercase());
        } else if ch.is_alphanumeric() {
            out.push(ch);
        } else {
            out.push('_');
        }
    }
    out.trim_end_matches('_').to_string()
}

fn module_name(path: &str) -> String {
    let stem = Path::new(path)
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "module".into());
    let s = to_snake_case(&stem);
    if s.is_empty() {
        "module".into()
    } else {
        s
    }
}

pub fn build_plan(root: &Path, inv: &Inventory) -> Result<MigrationPlan> {
    build_plan_with(root, inv, &Config::default())
}

pub fn build_plan_with(root: &Path, inv: &Inventory, config: &Config) -> Result<MigrationPlan> {
    let mut analyses = Vec::new();
    for s in &inv.sources {
        match analyze::analyze_file(root, &s.path, &s.language) {
            Ok(a) => analyses.push(a),
            Err(e) => eprintln!("warning: analyze {}: {}", s.path, e),
        }
    }

    let mut files = Vec::new();
    let mut stats = PlanStats::default();
    // `module_name` only sees the file stem, so two files with the same stem in
    // different packages would otherwise claim the same generated module.
    let mut used_modules: HashMap<(String, String), usize> = HashMap::new();
    for a in &analyses {
        let (classification, risk, reasons) = classify(a);
        match classification.as_str() {
            "pure" => stats.pure += 1,
            "logic" => stats.logic += 1,
            "ui" => stats.ui += 1,
            "platform" => stats.platform += 1,
            "native" => stats.native += 1,
            _ => stats.unsupported += 1,
        }
        stats.total += 1;
        let default_crate = if classification == "pure" || classification == "logic" {
            "domain"
        } else {
            "android-bridge"
        };
        let crate_name = config.crate_for(&classification, default_crate);
        let base_module = module_name(&a.path);
        let used = used_modules
            .entry((crate_name.clone(), base_module.clone()))
            .or_insert(0);
        *used += 1;
        let suggested_module = if *used == 1 {
            base_module
        } else {
            format!("{}_{}", base_module, used)
        };
        files.push(FilePlan {
            path: a.path.clone(),
            language: a.language.clone(),
            classification,
            risk,
            reasons,
            suggested_crate: crate_name,
            suggested_module,
            android_apis: a.android_apis.clone(),
        });
    }

    let order = topo_order(&analyses);
    Ok(MigrationPlan {
        generated_by: format!("droid2rust {}", env!("CARGO_PKG_VERSION")),
        root: inv.root.clone(),
        inventory: inv.clone(),
        analyses,
        files,
        order,
        stats,
    })
}

fn topo_order(analyses: &[SourceAnalysis]) -> Vec<String> {
    let mut fqcn_to_path: HashMap<String, String> = HashMap::new();
    for a in analyses {
        if let Some(pkg) = &a.package {
            for c in &a.classes {
                fqcn_to_path.insert(format!("{}.{}", pkg, c.name), a.path.clone());
            }
        }
    }
    let paths: Vec<String> = analyses.iter().map(|a| a.path.clone()).collect();
    let mut deps: HashMap<String, BTreeSet<String>> = HashMap::new();
    let mut dependents: HashMap<String, BTreeSet<String>> = HashMap::new();
    for a in analyses {
        let mut set = BTreeSet::new();
        for imp in &a.imports {
            let imp = imp.trim_end_matches(".*");
            if let Some(dep) = fqcn_to_path.get(imp) {
                if dep != &a.path {
                    set.insert(dep.clone());
                }
            }
        }
        for d in &set {
            dependents
                .entry(d.clone())
                .or_default()
                .insert(a.path.clone());
        }
        deps.insert(a.path.clone(), set);
    }

    let mut indegree: HashMap<String, usize> = paths.iter().map(|p| (p.clone(), 0)).collect();
    for (p, ds) in &deps {
        indegree.insert(p.clone(), ds.len());
    }
    let mut ready: BTreeSet<String> = indegree
        .iter()
        .filter(|(_, &d)| d == 0)
        .map(|(p, _)| p.clone())
        .collect();
    let mut order = Vec::new();
    while let Some(p) = ready.iter().next().cloned() {
        ready.remove(&p);
        order.push(p.clone());
        if let Some(nexts) = dependents.get(&p) {
            for n in nexts {
                if let Some(d) = indegree.get_mut(n) {
                    *d = d.saturating_sub(1);
                    if *d == 0 {
                        ready.insert(n.clone());
                    }
                }
            }
        }
    }
    if order.len() < paths.len() {
        let done: BTreeSet<_> = order.iter().cloned().collect();
        for p in paths {
            if !done.contains(&p) {
                order.push(p);
            }
        }
    }
    order
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_pure_and_ui() {
        let pure = analyze::analyze_source(
            "class A { int f(int x) { return x + 1; } }",
            "A.java",
            "java",
        )
        .unwrap();
        let (c, r, _) = classify(&pure);
        assert_eq!(c, "pure");
        assert_eq!(r, "low");

        let ui = analyze::analyze_source(
            "import android.app.Activity; public class M extends Activity { }",
            "M.java",
            "java",
        )
        .unwrap();
        let (c, _, _) = classify(&ui);
        assert_eq!(c, "ui");
    }

    #[test]
    fn reflection_is_unsupported() {
        let a = analyze::analyze_source(
            "class R { void f() { Class.forName(\"x\"); } }",
            "R.java",
            "java",
        )
        .unwrap();
        let (c, r, _) = classify(&a);
        assert_eq!(c, "unsupported");
        assert_eq!(r, "high");
    }

    #[test]
    fn snake_case() {
        assert_eq!(to_snake_case("MainActivity"), "main_activity");
        assert_eq!(to_snake_case("HTTPServer"), "h_t_t_p_server");
        assert_eq!(to_snake_case("user_repository"), "user_repository");
    }
}
