//! The secrets of the publishable guard: gitleaks, with its own default rules (`.gitleaks.toml` extends them), run with
//! no network on a copy of the repo's files. What it finds is said by file, line and rule, never by the secret.
use std::path::Path;
use std::process::Command;

/// The gitleaks program: HERDR_PROJECTS_GITLEAKS, or `gitleaks` on the PATH.
pub fn program() -> String { std::env::var("HERDR_PROJECTS_GITLEAKS").ok().filter(|p| !p.is_empty()).unwrap_or_else(|| "gitleaks".into()) }
/// That gitleaks is here and answers.
pub fn installed(gitleaks: &str) -> bool { Command::new(gitleaks).arg("version").output().is_ok_and(|o| o.status.success()) }

/// The secrets gitleaks finds in these files (path, content), with the config at `config`. Err: it could not run.
pub fn found(gitleaks: &str, files: &[(String, Vec<u8>)], config: &Path) -> Result<Vec<String>, String> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let dir = std::env::temp_dir().join(format!("publishable-{}-{now}", std::process::id()));
    let tree = dir.join("tree");
    let out = (|| {
        std::fs::create_dir_all(&tree).map_err(|e| e.to_string())?;
        for (f, b) in files {
            let p = tree.join(f);
            if let Some(d) = p.parent() { std::fs::create_dir_all(d).map_err(|e| e.to_string())?; }
            std::fs::write(&p, b).map_err(|e| e.to_string())?;
        }
        let report = dir.join("report.json");
        let o = Command::new(gitleaks).arg("dir").arg(&tree).arg("--config").arg(config)
            .args(["--no-banner", "--redact=100", "--report-format", "json", "--exit-code", "0", "--log-level", "error", "--report-path"]).arg(&report)
            .output().map_err(|e| format!("gitleaks could not start: {e}"))?;
        if !o.status.success() { return Err(format!("gitleaks failed: {}", String::from_utf8_lossy(&o.stderr).trim())); }
        let text = std::fs::read_to_string(&report).map_err(|e| format!("gitleaks wrote no report: {e}"))?;
        let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("gitleaks' report cannot be read: {e}"))?;
        let root = tree.to_string_lossy().to_string();
        Ok(v.as_array().map(|a| a.iter().map(|x| {
            let f = x["File"].as_str().unwrap_or("");
            let f = f.strip_prefix(&root).unwrap_or(f).trim_start_matches('/');
            format!("{f}:{}: a secret ({})", x["StartLine"].as_i64().unwrap_or(0), x["RuleID"].as_str().unwrap_or("?"))
        }).collect()).unwrap_or_default())
    })();
    let _ = std::fs::remove_dir_all(&dir);
    out
}
