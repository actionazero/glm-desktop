use std::path::PathBuf;
use std::process::Command;

#[test]
fn plugins_list_shows_example_and_check_validates_it() {
    let directory = tempfile::tempdir().expect("tempdir");
    let binary = env!("CARGO_BIN_EXE_glm");
    let list = Command::new(binary)
        .args(["plugins", "list"])
        .env("XDG_DATA_HOME", directory.path())
        .output()
        .expect("glm plugins list");
    assert!(
        list.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&list.stderr)
    );
    let stdout = String::from_utf8_lossy(&list.stdout);
    assert!(stdout.contains("plugin-hello"), "{stdout}");
    assert!(stdout.contains("hello-skill"), "{stdout}");
    assert!(stdout.contains("hello-mcp"), "{stdout}");

    let plugin_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/plugin-hello");
    let check = Command::new(binary)
        .args(["plugins", "check"])
        .arg(&plugin_dir)
        .env("XDG_DATA_HOME", directory.path())
        .output()
        .expect("glm plugins check");
    assert!(
        check.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&check.stderr)
    );
    assert!(String::from_utf8_lossy(&check.stdout).contains("Manifeste valide"));
}

#[test]
fn plugins_install_and_remove_roundtrip_via_cli() {
    let directory = tempfile::tempdir().expect("tempdir");
    let binary = env!("CARGO_BIN_EXE_glm");
    let plugin_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/plugin-hello");
    let install = Command::new(binary)
        .args(["plugins", "install"])
        .arg(&plugin_dir)
        .env("XDG_DATA_HOME", directory.path())
        .output()
        .expect("glm plugins install");
    assert!(
        install.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&install.stderr)
    );
    assert!(directory
        .path()
        .join("glm-desktop/plugins/plugin-hello/plugin.json")
        .is_file());
    assert!(directory
        .path()
        .join("glm-desktop/skills/hello-skill/SKILL.md")
        .is_file());

    let remove = Command::new(binary)
        .args(["plugins", "remove", "plugin-hello"])
        .env("XDG_DATA_HOME", directory.path())
        .output()
        .expect("glm plugins remove");
    assert!(
        remove.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&remove.stderr)
    );
    assert!(!directory
        .path()
        .join("glm-desktop/plugins/plugin-hello")
        .exists());
    assert!(!directory
        .path()
        .join("glm-desktop/skills/hello-skill")
        .exists());
}
