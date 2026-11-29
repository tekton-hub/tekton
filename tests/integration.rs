use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn tekton_bin() -> &'static str {
    env!("CARGO_BIN_EXE_tekton")
}

fn tmp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("tekton-integration-{name}"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// Returns an isolated XDG_CACHE_HOME for a test so parallel tests don't share the tekton cache.
fn isolated_cache(name: &str) -> PathBuf {
    tmp_dir(&format!("cache-{name}"))
}

fn git(dir: &Path, args: &[&str]) {
    let status = Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_AUTHOR_NAME", "test")
        .env("GIT_AUTHOR_EMAIL", "test@test.com")
        .env("GIT_COMMITTER_NAME", "test")
        .env("GIT_COMMITTER_EMAIL", "test@test.com")
        .status()
        .expect("git command failed to spawn");
    assert!(status.success(), "git {args:?} failed");
}

fn write(dir: &Path, rel: &str, content: &str) {
    let path = dir.join(rel);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, content).unwrap();
}

/// Creates a local git repo with a template at the given version tag.
fn make_template_repo(name: &str) -> PathBuf {
    let repo = tmp_dir(&format!("repo-{name}"));
    git(&repo, &["init"]);
    git(&repo, &["checkout", "-b", "main"]);

    write(
        &repo,
        "template.toml",
        r#"
name = "go-service"
description = "A Go service template"
platform_files = ["Makefile"]

[[variables]]
name = "service_name"
description = "Name of the service"
default = "my-service"
"#,
    );
    write(
        &repo,
        "files/main.go.j2",
        "package main // service: {{ service_name }}",
    );
    write(&repo, "files/Makefile", "build:\n\tgo build ./...");

    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-m", "initial"]);
    git(&repo, &["tag", "1.0.0"]);

    repo
}

/// Adds a 1.1.0 version tag to an existing template repo.
fn add_template_v110(repo: &Path) {
    write(repo, "files/Makefile", "build:\n\tgo build -v ./...");
    write(repo, "migration.md", "## 1.1.0\n- Updated build flags");
    write(
        repo,
        "template.toml",
        r#"
name = "go-service"
description = "A Go service template"
platform_files = ["Makefile"]

[[variables]]
name = "service_name"
description = "Name of the service"
default = "my-service"
"#,
    );
    git(repo, &["add", "."]);
    git(repo, &["commit", "-m", "v1.1.0"]);
    git(repo, &["tag", "1.1.0"]);
}

fn source_url(repo: &Path) -> String {
    format!("git+file://{}", repo.display())
}

#[test]
fn init_creates_project_from_local_template() {
    let repo = make_template_repo("init");
    let dest = tmp_dir("init-dest");
    let cache = isolated_cache("init");

    let output = Command::new(tekton_bin())
        .args([
            "init",
            "go-service",
            dest.to_str().unwrap(),
            "--source",
            &source_url(&repo),
            "--var",
            "service_name=payment",
            "--no-hooks",
        ])
        .env("XDG_CACHE_HOME", &cache)
        .output()
        .expect("failed to run tekton");

    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "tekton init failed:\nstdout: {stdout}\nstderr: {stderr}"
    );

    // Rendered template file should exist without .j2 extension
    let main_go = dest.join("main.go");
    assert!(main_go.exists(), "main.go not found");
    let content = fs::read_to_string(&main_go).unwrap();
    assert!(
        content.contains("payment"),
        "variable substitution failed: {content}"
    );

    // Non-template file should be copied as-is
    let makefile = dest.join("Makefile");
    assert!(makefile.exists(), "Makefile not found");

    // project.toml should be written
    let project_toml = dest.join("project.toml");
    assert!(project_toml.exists(), "project.toml not found");
    let project_content = fs::read_to_string(&project_toml).unwrap();
    assert!(
        project_content.contains("go-service"),
        "template name missing from project.toml"
    );
    assert!(
        project_content.contains("1.0.0"),
        "version missing from project.toml"
    );
    assert!(
        project_content.contains("payment"),
        "var missing from project.toml"
    );
}

#[test]
fn update_applies_new_version() {
    // Start with a repo that has only 1.0.0
    let repo = make_template_repo("update");
    let project = tmp_dir("update-project");
    let cache = isolated_cache("update");

    // Init at 1.0.0 (the only version available)
    let init_output = Command::new(tekton_bin())
        .args([
            "init",
            "go-service",
            project.to_str().unwrap(),
            "--source",
            &source_url(&repo),
            "--var",
            "service_name=payments",
            "--no-hooks",
        ])
        .env("XDG_CACHE_HOME", &cache)
        .output()
        .expect("failed to run tekton init");

    assert!(
        init_output.status.success(),
        "init failed: {}",
        String::from_utf8_lossy(&init_output.stderr)
    );

    // Verify we're at 1.0.0
    let project_toml = fs::read_to_string(project.join("project.toml")).unwrap();
    assert!(
        project_toml.contains("1.0.0"),
        "expected 1.0.0 after init: {project_toml}"
    );

    // Now add 1.1.0 to the repo (simulates template author releasing a new version)
    add_template_v110(&repo);

    // Run update with --yes to skip interactive confirmation
    let update_output = Command::new(tekton_bin())
        .args(["update", "--yes", "--no-hooks"])
        .env("XDG_CACHE_HOME", &cache)
        .current_dir(&project)
        .output()
        .expect("failed to run tekton update");

    let stderr = String::from_utf8_lossy(&update_output.stderr);
    let stdout = String::from_utf8_lossy(&update_output.stdout);
    assert!(
        update_output.status.success(),
        "tekton update failed:\nstdout: {stdout}\nstderr: {stderr}"
    );

    // project.toml should now reflect 1.1.0
    let updated_project_toml = fs::read_to_string(project.join("project.toml")).unwrap();
    assert!(
        updated_project_toml.contains("1.1.0"),
        "version not updated: {updated_project_toml}"
    );

    // The platform file (Makefile) should be updated to the new version
    let makefile = fs::read_to_string(project.join("Makefile")).unwrap();
    assert!(
        makefile.contains("-v"),
        "Makefile not updated to 1.1.0 content: {makefile}"
    );
}
