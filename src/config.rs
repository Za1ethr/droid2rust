//! Project configuration: `droid2rust.toml` at the Android project root.
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Config {
    /// Relative paths (file or directory prefix) to skip during scan.
    #[serde(default)]
    pub exclude: Vec<String>,
    /// Extra type mappings: source type -> Rust type. Overrides built-in rules.
    #[serde(default)]
    pub type_map: HashMap<String, String>,
    /// Override the target crate for a classification (pure/logic/ui/platform/native).
    #[serde(default)]
    pub crate_map: HashMap<String, String>,
}

impl Config {
    pub fn load(root: &Path, explicit: Option<&Path>) -> Result<Config> {
        let path: Option<PathBuf> = match explicit {
            Some(p) => Some(p.to_path_buf()),
            None => {
                let candidate = root.join("droid2rust.toml");
                if candidate.exists() {
                    Some(candidate)
                } else {
                    None
                }
            }
        };
        match path {
            None => Ok(Config::default()),
            Some(p) => {
                let text = fs::read_to_string(&p)
                    .with_context(|| format!("read config {}", p.display()))?;
                let cfg: Config = toml::from_str(&text)
                    .with_context(|| format!("parse config {}", p.display()))?;
                cfg.validate()
                    .with_context(|| format!("config {}", p.display()))?;
                Ok(cfg)
            }
        }
    }

    pub fn is_excluded(&self, rel_path: &str) -> bool {
        let rel = rel_path.trim_start_matches("./");
        self.exclude.iter().any(|raw| {
            let pat = raw.trim().trim_start_matches("./").trim_end_matches('/');
            if pat.is_empty() {
                return false;
            }
            rel == pat
                || rel.starts_with(&format!("{}/", pat))
                || rel.contains(&format!("/{}/", pat))
        })
    }

    pub fn crate_for(&self, classification: &str, default: &str) -> String {
        self.crate_map
            .get(classification)
            .cloned()
            .unwrap_or_else(|| default.to_string())
    }

    /// The generated workspace only has `domain` and `android-bridge`; reject
    /// crate_map targets that emit/status would silently send to the bridge.
    pub fn validate(&self) -> Result<()> {
        for (class, target) in &self.crate_map {
            if !matches!(target.as_str(), "domain" | "android-bridge") {
                anyhow::bail!(
                    "crate_map.{} = {:?} is not supported; use \"domain\" or \"android-bridge\"",
                    class,
                    target
                );
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn excludes_prefixes() {
        let c = Config {
            exclude: vec!["build/".into(), "app/src/androidTest".into()],
            ..Default::default()
        };
        assert!(c.is_excluded("build/generated/Foo.java"));
        assert!(c.is_excluded("app/src/androidTest/java/Foo.java"));
        assert!(!c.is_excluded("app/src/main/java/Foo.java"));
    }

    #[test]
    fn parses_toml() {
        let text = r#"
exclude = ["build/"]
[type_map]
"android.content.Context" = "Context"
[crate_map]
platform = "android-bridge"
"#;
        let c: Config = toml::from_str(text).unwrap();
        assert_eq!(c.exclude, vec!["build/"]);
        assert_eq!(
            c.type_map.get("android.content.Context").unwrap(),
            "Context"
        );
        assert_eq!(c.crate_for("platform", "x"), "android-bridge");
        assert_eq!(c.crate_for("pure", "domain"), "domain");
    }

    #[test]
    fn rejects_unknown_target_crate() {
        let c = Config {
            crate_map: [("pure".to_string(), "core".to_string())]
                .into_iter()
                .collect(),
            ..Default::default()
        };
        assert!(c.validate().is_err());
    }
}
