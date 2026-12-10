//! scripts/install-updater.sh on macOS (uname, launchctl and id played by scripts in a scratch home): it writes its own
//! LaunchAgent, by its exact label, and never unloads or removes any other LaunchAgent, whatever it runs or watches,
//! even one that runs or watches the same script or has a label close to its own.
use super::{exec, read, write};
use std::path::Path;

fn plist(label: &str, body: &str) -> String {
    format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\">\n<dict>\n  <key>Label</key><string>{label}</string>\n{body}</dict>\n</plist>\n")
}

#[test]
fn real_programs_the_macos_updater_touches_no_launchagent_but_its_own() {
    let dir = std::env::temp_dir().join(format!("sw-updater-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let home = dir.join("home");
    let agents = home.join("Library/LaunchAgents");
    let script = dir.join("sw/data/bin/install-release.sh").display().to_string();
    let arg = |s: &str| format!("<string>{s}</string>");
    // every LaunchAgent that is not the updater's, however close to it: each must stay as it is, and stay loaded
    let foreign = [
        ("com.example.watcher", format!("  <key>ProgramArguments</key><array>{}</array>\n  <key>WatchPaths</key><array>{}</array>\n", arg("/usr/bin/true"), arg(&script))),
        ("com.example.runs-it", format!("  <key>ProgramArguments</key><array>{}{}{}</array>\n", arg("/bin/sh"), arg(&script), arg("latest"))),
        ("herdr-projects.update.backup", format!("  <key>ProgramArguments</key><array>{}{}</array>\n", arg("/bin/sh"), arg(&script))),
        ("herdr-projects-update", format!("  <key>ProgramArguments</key><array>{}{}</array>\n", arg("/bin/sh"), arg(&script))),
        ("other", String::new()),
    ];
    for (label, body) in &foreign { write(&agents.join(format!("{label}.plist")), &plist(label, body)); }
    let fake = dir.join("fake");
    let log = dir.join("launchctl.log");
    exec(&fake.join("uname"), "#!/bin/sh\necho Darwin\n");
    exec(&fake.join("id"), "#!/bin/sh\necho 501\n");
    exec(&fake.join("sleep"), "#!/bin/sh\n");
    exec(&fake.join("launchctl"), &format!("#!/bin/sh\necho \"$*\" >> {}\n", log.display()));
    let o = std::process::Command::new("sh").arg(Path::new("scripts/install-updater.sh").canonicalize().unwrap())
        .env("HOME", &home).env("HERDR_PROJECTS_HOME", dir.join("sw")).env("PATH", format!("{}:/usr/bin:/bin", fake.display()))
        .output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    for (label, body) in &foreign { assert_eq!(read(&agents.join(format!("{label}.plist"))), plist(label, body), "{label} changed"); }
    assert!(read(&agents.join("herdr-projects.update.plist")).contains(&arg(&script)));
    let asked = read(&log);
    assert_eq!(asked, "bootout gui/501/herdr-projects.update\nbootstrap gui/501 ".to_string() + &agents.join("herdr-projects.update.plist").display().to_string() + "\n");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The project the timer tells, as the updater wrote it in its LaunchAgent (macOS) or its service (Linux).
fn kept_project(home: &Path, os: &str) -> String {
    if os == "Darwin" {
        let t = read(&home.join("Library/LaunchAgents/herdr-projects.update.plist"));
        t.split("<key>TELL_PROJECT</key><string>").nth(1).and_then(|r| r.split("</string>").next()).unwrap_or("?").to_string()
    } else {
        let t = read(&home.join(".config/systemd/user/herdr-projects-update.service"));
        t.lines().find_map(|l| l.strip_prefix("Environment=TELL_PROJECT=")).unwrap_or("?").to_string()
    }
}

/// Every sequence of runs, on both systems: a run that is not given TELL_PROJECT keeps the project the timer has; one
/// given it (empty too) writes it.
#[test]
fn real_programs_the_updater_writes_only_the_project_it_is_given_and_keeps_the_one_it_has() {
    for os in ["Darwin", "Linux"] {
        let dir = std::env::temp_dir().join(format!("sw-updater-keep-{}-{os}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (home, fake) = (dir.join("home"), dir.join("fake"));
        exec(&fake.join("uname"), &format!("#!/bin/sh\necho {os}\n"));
        exec(&fake.join("id"), "#!/bin/sh\necho 501\n");
        exec(&fake.join("sleep"), "#!/bin/sh\n");
        for f in ["launchctl", "systemctl"] { exec(&fake.join(f), "#!/bin/sh\nexit 0\n"); }
        let mut want = String::new();
        for given in [Some("tools"), None, None, Some("other"), None, Some(""), None, Some("tools")] {
            let mut c = std::process::Command::new("sh");
            c.arg(Path::new("scripts/install-updater.sh").canonicalize().unwrap()).env("HOME", &home).env("HERDR_PROJECTS_HOME", dir.join("sw"))
                .env("PATH", format!("{}:/usr/bin:/bin", fake.display())).env_remove("TELL_PROJECT").env_remove("XDG_CONFIG_HOME");
            if let Some(p) = given { c.env("TELL_PROJECT", p); want = p.to_string(); }
            let o = c.output().unwrap();
            assert!(o.status.success(), "{os} {given:?}: {}", String::from_utf8_lossy(&o.stderr));
            assert_eq!(kept_project(&home, os), want, "{os}, after a run given {given:?}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
