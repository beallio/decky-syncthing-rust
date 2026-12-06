use std::fs;
use std::path::PathBuf;

use serde_json::Value;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("backend-rust must live directly under repo root")
        .to_path_buf()
}

fn read_repo_file(rel: &str) -> String {
    let path = repo_root().join(rel);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("failed reading {}: {e}", path.display()))
}

#[test]
fn plugin_json_uses_distinct_fork_identity() {
    let plugin: Value =
        serde_json::from_str(&read_repo_file("plugin.json")).expect("valid plugin.json");

    assert_eq!(plugin["name"], "Syncthing (Rust)");
    assert_eq!(plugin["author"], "beallio (original by Capypara)");

    let description = plugin["publish"]["description"]
        .as_str()
        .expect("publish.description string");
    assert!(
        description.contains("Uninstall the original Syncthing plugin first."),
        "publish.description must warn users to uninstall upstream first: {description}"
    );

    assert_eq!(
        plugin["publish"]["image"],
        "https://raw.githubusercontent.com/beallio/decky-syncthing-rust/main/banner.png"
    );
}

#[test]
fn package_json_uses_distinct_fork_metadata() {
    let pkg: Value =
        serde_json::from_str(&read_repo_file("package.json")).expect("valid package.json");

    assert_eq!(pkg["name"], "decky-syncthing-rust");
    assert_eq!(pkg["author"], "beallio (original by Capypara)");
    assert_eq!(
        pkg["repository"]["url"],
        "git+https://github.com/beallio/decky-syncthing-rust.git"
    );
    assert_eq!(
        pkg["bugs"]["url"],
        "https://github.com/beallio/decky-syncthing-rust/issues"
    );
    assert_eq!(
        pkg["homepage"],
        "https://github.com/beallio/decky-syncthing-rust#readme"
    );
}

#[test]
fn packaging_and_ci_use_decky_syncthing_rust_folder_and_zip() {
    let package_sh = read_repo_file("scripts/package.sh");
    assert!(
        package_sh.contains("name=\"decky-syncthing-rust\""),
        "scripts/package.sh must set name=\"decky-syncthing-rust\""
    );
    assert!(
        !package_sh.contains("plugin_dir=\"decky-syncthing\""),
        "scripts/package.sh must not package into upstream folder decky-syncthing"
    );
    assert!(
        package_sh.contains("out/$name.zip") || package_sh.contains("out/${name}.zip"),
        "scripts/package.sh must output out/decky-syncthing-rust.zip"
    );

    let workflow = read_repo_file(".github/workflows/push.yml");
    assert!(
        workflow.contains("upload/decky-syncthing-rust/bin"),
        "CI must stage into upload/decky-syncthing-rust/"
    );
    assert!(
        !workflow.contains("upload/decky-syncthing/"),
        "CI must not stage into upstream folder upload/decky-syncthing/"
    );
    assert!(
        workflow.contains("../decky-syncthing-rust.zip"),
        "CI must archive decky-syncthing-rust.zip"
    );
    assert!(
        workflow.contains("decky-syncthing-rust.zip.sha256"),
        "CI release must publish decky-syncthing-rust.zip.sha256"
    );
    assert!(
        workflow.contains("--title \"Syncthing (Rust) $GITHUB_REF_NAME\""),
        "CI release title must use Syncthing (Rust)"
    );
}

#[test]
fn frontend_uses_fork_plugin_name() {
    let index_tsx = read_repo_file("src/index.tsx");
    assert!(
        index_tsx.contains("name: \"Syncthing (Rust)\""),
        "src/index.tsx should declare name: \"Syncthing (Rust)\""
    );
    assert!(
        !index_tsx.contains("name: \"Syncthing\""),
        "src/index.tsx should not hardcode upstream name: \"Syncthing\""
    );
}
