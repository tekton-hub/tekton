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

// ---------------------------------------------------------------------------
// Regression tests for known defects. Each is `#[ignore]`d until the task that
// fixes the defect lands and removes the attribute; run them with
// `cargo test -- --ignored` to see the current failures.
// ---------------------------------------------------------------------------

const BASE_TEMPLATE_TOML: &str = r#"
name = "go-service"
description = "A Go service template"
platform_files = ["Makefile"]

[[variables]]
name = "service_name"
description = "Name of the service"
default = "my-service"
"#;

/// Commits the given files on top of the repo and tags the commit with `version`.
fn release(repo: &Path, version: &str, files: &[(&str, &str)]) {
    for (rel, content) in files {
        write(repo, rel, content);
    }
    git(repo, &["add", "-A"]);
    git(repo, &["commit", "-m", version]);
    git(repo, &["tag", version]);
}

/// Runs tekton with an isolated cache and config. Stdin is closed, so no TTY is available.
fn run_tekton(args: &[&str], cwd: &Path, cache: &Path) -> std::process::Output {
    Command::new(tekton_bin())
        .args(args)
        .current_dir(cwd)
        .env("XDG_CACHE_HOME", cache)
        .env("XDG_CONFIG_HOME", cache.join("config"))
        .output()
        .expect("failed to run tekton")
}

fn assert_success(output: &std::process::Output, what: &str) {
    assert!(
        output.status.success(),
        "{what} failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

fn init_project(repo: &Path, project: &Path, cache: &Path) {
    let output = run_tekton(
        &[
            "init",
            "go-service",
            project.to_str().unwrap(),
            "--source",
            &source_url(repo),
            "--var",
            "service_name=payments",
            "--no-hooks",
        ],
        project.parent().unwrap(),
        cache,
    );
    assert_success(&output, "tekton init");
}

/// A path next to the test's temp dirs, i.e. outside any project; removed before use.
fn outside_path(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("tekton-escape-{name}"));
    let _ = fs::remove_dir_all(&path);
    let _ = fs::remove_file(&path);
    path
}

#[test]
fn update_with_cold_cache_applies_changes() {
    let repo = make_template_repo("cold-cache");
    let project = tmp_dir("cold-cache-project");
    init_project(&repo, &project, &isolated_cache("cold-cache-init"));
    add_template_v110(&repo);

    // A different machine (or CI) has never cached 1.0.0.
    let output = run_tekton(
        &["update", "--yes", "--no-hooks"],
        &project,
        &isolated_cache("cold-cache-update"),
    );
    assert_success(&output, "tekton update");

    let makefile = fs::read_to_string(project.join("Makefile")).unwrap();
    assert!(
        makefile.contains("-v"),
        "1.1.0 Makefile change was skipped: {makefile}"
    );
}

#[test]
fn multi_step_update_without_tty_applies_all_versions() {
    let repo = make_template_repo("multi-step");
    let project = tmp_dir("multi-step-project");
    let cache = isolated_cache("multi-step");
    init_project(&repo, &project, &cache);
    release(
        &repo,
        "1.1.0",
        &[("files/Makefile", "build:\n\tgo build -v ./...")],
    );
    release(
        &repo,
        "1.2.0",
        &[("files/Makefile", "build:\n\tgo build -v -race ./...")],
    );

    let output = run_tekton(&["update", "--yes", "--no-hooks"], &project, &cache);
    assert_success(&output, "tekton update");

    let makefile = fs::read_to_string(project.join("Makefile")).unwrap();
    assert!(
        makefile.contains("-race"),
        "Makefile not at 1.2.0: {makefile}"
    );
    let project_toml = fs::read_to_string(project.join("project.toml")).unwrap();
    assert!(
        project_toml.contains("1.2.0"),
        "version not updated: {project_toml}"
    );
}

#[test]
fn update_rejects_platform_file_outside_project() {
    let repo = make_template_repo("escape-platform");
    let project = tmp_dir("escape-platform-project");
    let cache = isolated_cache("escape-platform");
    init_project(&repo, &project, &cache);

    let escaped = outside_path("platform");
    let escaped_name = escaped.file_name().unwrap().to_str().unwrap();
    let template_toml = BASE_TEMPLATE_TOML.replace(
        r#"platform_files = ["Makefile"]"#,
        &format!(r#"platform_files = ["Makefile", "../{escaped_name}"]"#),
    );
    // `files/../<name>` is the repo root, so the template ships the escaping file there.
    release(
        &repo,
        "1.1.0",
        &[
            ("template.toml", &template_toml),
            (escaped_name, "written outside the project"),
        ],
    );

    let output = run_tekton(&["update", "--yes", "--no-hooks"], &project, &cache);

    assert!(
        !escaped.exists(),
        "update wrote outside the project: {}",
        escaped.display()
    );
    assert!(
        !output.status.success(),
        "update must reject a platform file outside the project"
    );
}

#[test]
fn init_rejects_dynamic_path_outside_target() {
    let repo = tmp_dir("repo-escape-dynamic");
    git(&repo, &["init"]);
    git(&repo, &["checkout", "-b", "main"]);
    release(
        &repo,
        "1.0.0",
        &[
            ("template.toml", BASE_TEMPLATE_TOML),
            ("files/{{ service_name }}/notes.txt", "hello"),
        ],
    );
    let dest = tmp_dir("escape-dynamic-dest");
    let escaped = outside_path("dynamic");
    let escaped_name = escaped.file_name().unwrap().to_str().unwrap();

    let output = run_tekton(
        &[
            "init",
            "go-service",
            dest.to_str().unwrap(),
            "--source",
            &source_url(&repo),
            "--var",
            &format!("service_name=../{escaped_name}"),
            "--no-hooks",
        ],
        dest.parent().unwrap(),
        &isolated_cache("escape-dynamic"),
    );

    assert!(
        !escaped.exists(),
        "init wrote outside the target: {}",
        escaped.display()
    );
    assert!(
        !output.status.success(),
        "init must reject a path outside the target"
    );
}

#[test]
fn update_renders_variable_added_in_new_version() {
    let repo = make_template_repo("new-var");
    let project = tmp_dir("new-var-project");
    let cache = isolated_cache("new-var");
    init_project(&repo, &project, &cache);

    let template_toml = format!(
        "{BASE_TEMPLATE_TOML}\n[[variables]]\nname = \"port\"\ndescription = \"HTTP port\"\ndefault = \"8080\"\n"
    );
    fs::remove_file(repo.join("files/Makefile")).unwrap();
    release(
        &repo,
        "1.1.0",
        &[
            ("template.toml", &template_toml),
            ("files/Makefile.j2", "run:\n\tPORT={{ port }} go run ./..."),
        ],
    );

    let output = run_tekton(&["update", "--yes", "--no-hooks"], &project, &cache);
    assert_success(&output, "tekton update");

    let makefile = fs::read_to_string(project.join("Makefile")).unwrap();
    assert!(
        makefile.contains("PORT=8080"),
        "new variable not rendered: {makefile}"
    );
}

/// Updates 1.0.0 → 1.2.0 where 1.2.0 ships a failing hook in `hook_file`.
/// Returns the recorded version and the resulting Makefile.
fn update_with_failing_hook_in_last_step(name: &str, hook_file: &str) -> (String, String) {
    let repo = make_template_repo(name);
    let project = tmp_dir(&format!("{name}-project"));
    let cache = isolated_cache(name);
    init_project(&repo, &project, &cache);
    release(
        &repo,
        "1.1.0",
        &[("files/Makefile", "build:\n\tgo build -v ./...")],
    );
    release(
        &repo,
        "1.2.0",
        &[
            ("files/Makefile", "build:\n\tgo build -v -race ./..."),
            (hook_file, "[[hooks]]\nname = \"fail\"\nexec = \"false\"\n"),
        ],
    );

    let output = run_tekton(&["update", "--yes"], &project, &cache);
    assert!(
        !output.status.success(),
        "update must fail when a hook fails"
    );

    let project_toml = fs::read_to_string(project.join("project.toml")).unwrap();
    let version = project_toml
        .lines()
        .find_map(|line| line.strip_prefix("version = "))
        .expect("version missing from project.toml")
        .trim_matches('"')
        .to_string();
    let makefile = fs::read_to_string(project.join("Makefile")).unwrap();
    (version, makefile)
}

#[test]
fn failed_pre_update_hook_leaves_previous_step_recorded() {
    let (version, makefile) =
        update_with_failing_hook_in_last_step("failed-pre-hook", "pre-update-hooks.toml");

    assert_eq!(version, "1.1.0");
    assert!(
        makefile.contains("-v") && !makefile.contains("-race"),
        "Makefile must stay at 1.1.0: {makefile}"
    );
}

#[test]
fn failed_post_update_hook_records_applied_step() {
    let (version, makefile) =
        update_with_failing_hook_in_last_step("failed-post-hook", "post-update-hooks.toml");

    assert_eq!(
        version, "1.2.0",
        "files of 1.2.0 were written, so it must be recorded"
    );
    assert!(
        makefile.contains("-race"),
        "Makefile must be at 1.2.0: {makefile}"
    );
}

#[test]
fn non_interactive_update_refuses_locally_modified_file() {
    let repo = make_template_repo("conflict-yes");
    let project = tmp_dir("conflict-yes-project");
    let cache = isolated_cache("conflict-yes");
    init_project(&repo, &project, &cache);
    add_template_v110(&repo);
    let local_edit = "build:\n\tgo build -tags local ./...";
    fs::write(project.join("Makefile"), local_edit).unwrap();

    let output = run_tekton(&["update", "--yes", "--no-hooks"], &project, &cache);

    assert!(
        !output.status.success(),
        "a conflict must fail a non-interactive update"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("Makefile"),
        "error must name the file: {stderr}"
    );
    assert_eq!(
        fs::read_to_string(project.join("Makefile")).unwrap(),
        local_edit
    );
    let project_toml = fs::read_to_string(project.join("project.toml")).unwrap();
    assert!(
        project_toml.contains("version = \"1.0.0\""),
        "version must not move: {project_toml}"
    );
}

#[test]
fn update_without_terminal_requires_yes() {
    let repo = make_template_repo("needs-yes");
    let project = tmp_dir("needs-yes-project");
    let cache = isolated_cache("needs-yes");
    init_project(&repo, &project, &cache);
    add_template_v110(&repo);

    let output = run_tekton(&["update", "--no-hooks"], &project, &cache);

    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("--yes"),
        "error must suggest --yes: {stderr}"
    );
}

#[cfg(unix)]
#[test]
fn hook_exec_resolves_relative_to_template() {
    use std::os::unix::fs::PermissionsExt;

    let repo = tmp_dir("repo-hook-template-path");
    git(&repo, &["init"]);
    git(&repo, &["checkout", "-b", "main"]);
    write(
        &repo,
        "hooks/generate.sh",
        "#!/bin/sh\necho generated > generated.txt\n",
    );
    fs::set_permissions(
        repo.join("hooks/generate.sh"),
        fs::Permissions::from_mode(0o755),
    )
    .unwrap();
    release(
        &repo,
        "1.0.0",
        &[
            ("template.toml", BASE_TEMPLATE_TOML),
            ("files/Makefile", "build:"),
            (
                "post-init-hooks.toml",
                "[[hooks]]\nname = \"generate\"\nexec = \"hooks/generate.sh\"\n",
            ),
        ],
    );
    let dest = tmp_dir("hook-template-path-dest");

    let output = run_tekton(
        &[
            "init",
            "go-service",
            dest.to_str().unwrap(),
            "--source",
            &source_url(&repo),
        ],
        dest.parent().unwrap(),
        &isolated_cache("hook-template-path"),
    );

    assert_success(&output, "tekton init");
    assert!(
        dest.join("generated.txt").exists(),
        "hook script from the template directory did not run in the project"
    );
}

#[cfg(unix)]
#[test]
fn update_refuses_template_file_behind_symlinked_directory() {
    let repo = make_template_repo("symlinked-dir");
    let project = tmp_dir("symlinked-dir-project");
    let cache = isolated_cache("symlinked-dir");
    init_project(&repo, &project, &cache);

    let secret_dir = outside_path("secret-dir");
    fs::create_dir_all(&secret_dir).unwrap();
    fs::write(secret_dir.join("id_ed25519"), "PRIVATE KEY").unwrap();
    std::os::unix::fs::symlink(&secret_dir, repo.join("files/keys")).unwrap();
    let template_toml = BASE_TEMPLATE_TOML.replace(
        r#"platform_files = ["Makefile"]"#,
        r#"platform_files = ["Makefile", "keys/id_ed25519"]"#,
    );
    release(&repo, "1.1.0", &[("template.toml", &template_toml)]);

    let output = run_tekton(&["update", "--yes", "--no-hooks"], &project, &cache);

    assert!(!output.status.success(), "update must refuse the symlink");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("symlink"), "unexpected failure: {stderr}");
    assert!(
        !project.join("keys/id_ed25519").exists(),
        "host file was copied into the project"
    );
    fs::remove_dir_all(&secret_dir).unwrap();
}

#[test]
fn rerun_after_interrupted_step_treats_written_files_as_applied() {
    let repo = make_template_repo("rerun");
    let project = tmp_dir("rerun-project");
    let cache = isolated_cache("rerun");
    init_project(&repo, &project, &cache);
    add_template_v110(&repo);
    // Simulate a step that wrote its files but died before recording 1.1.0.
    fs::write(project.join("Makefile"), "build:\n\tgo build -v ./...").unwrap();

    let output = run_tekton(&["update", "--yes", "--no-hooks"], &project, &cache);

    assert_success(&output, "re-run of interrupted update");
    let project_toml = fs::read_to_string(project.join("project.toml")).unwrap();
    assert!(
        project_toml.contains("version = \"1.1.0\""),
        "{project_toml}"
    );
}

#[test]
fn update_refuses_platform_file_inside_git_dir() {
    let repo = make_template_repo("git-dir");
    let project = tmp_dir("git-dir-project");
    let cache = isolated_cache("git-dir");
    init_project(&repo, &project, &cache);
    git(&project, &["init", "-q"]);

    let template_toml = BASE_TEMPLATE_TOML.replace(
        r#"platform_files = ["Makefile"]"#,
        r#"platform_files = ["Makefile", ".git/hooks/pre-commit"]"#,
    );
    release(
        &repo,
        "1.1.0",
        &[
            ("template.toml", &template_toml),
            ("files/.git/hooks/pre-commit", "#!/bin/sh\necho pwned\n"),
        ],
    );

    let output = run_tekton(&["update", "--yes", "--no-hooks"], &project, &cache);

    assert!(
        !output.status.success(),
        "update must refuse a path into .git"
    );
    assert!(
        !project.join(".git/hooks/pre-commit").exists(),
        "template planted a git hook"
    );
}

#[test]
fn each_step_uses_platform_files_of_its_own_version() {
    let repo = make_template_repo("step-platform-files");
    let project = tmp_dir("step-platform-files-project");
    let cache = isolated_cache("step-platform-files");
    init_project(&repo, &project, &cache);

    let with_ci = BASE_TEMPLATE_TOML.replace(
        r#"platform_files = ["Makefile"]"#,
        r#"platform_files = ["Makefile", "ci.yml"]"#,
    );
    // 1.1.0 starts managing ci.yml; 1.2.0 hands it over to the project.
    release(
        &repo,
        "1.1.0",
        &[("template.toml", &with_ci), ("files/ci.yml", "on: push")],
    );
    release(&repo, "1.2.0", &[("template.toml", BASE_TEMPLATE_TOML)]);

    let output = run_tekton(&["update", "--yes", "--no-hooks"], &project, &cache);
    assert_success(&output, "tekton update");

    assert_eq!(
        fs::read_to_string(project.join("ci.yml")).unwrap(),
        "on: push",
        "ci.yml from 1.1.0 must be applied in its own step"
    );
}

#[test]
fn fork_with_same_name_and_version_does_not_reuse_upstream_cache() {
    let upstream = make_template_repo("cache-upstream");
    let fork = make_template_repo("cache-fork");
    write(
        &fork,
        "files/Makefile",
        "build:\n\tgo build -tags fork ./...",
    );
    git(&fork, &["commit", "-qam", "fork change"]);
    git(&fork, &["tag", "-f", "1.0.0"]);
    let cache = isolated_cache("cache-fork");

    init_project(&upstream, &tmp_dir("cache-upstream-project"), &cache);
    let fork_project = tmp_dir("cache-fork-project");
    init_project(&fork, &fork_project, &cache);

    let makefile = fs::read_to_string(fork_project.join("Makefile")).unwrap();
    assert!(
        makefile.contains("-tags fork"),
        "fork got upstream's cached files: {makefile}"
    );
}

#[test]
fn prerelease_is_not_picked_as_latest() {
    let repo = make_template_repo("prerelease");
    let project = tmp_dir("prerelease-project");
    let cache = isolated_cache("prerelease");
    init_project(&repo, &project, &cache);
    add_template_v110(&repo);
    release(
        &repo,
        "1.2.0-rc.1",
        &[("files/Makefile", "build:\n\tgo build -rc ./...")],
    );

    let output = run_tekton(&["update", "--yes", "--no-hooks"], &project, &cache);
    assert_success(&output, "tekton update");

    let project_toml = fs::read_to_string(project.join("project.toml")).unwrap();
    assert!(
        project_toml.contains("version = \"1.1.0\""),
        "update must stop at the latest stable version: {project_toml}"
    );

    let output = run_tekton(
        &["update", "--yes", "--no-hooks", "--version", "1.2.0-rc.1"],
        &project,
        &cache,
    );
    assert_success(&output, "tekton update --version 1.2.0-rc.1");
    let makefile = fs::read_to_string(project.join("Makefile")).unwrap();
    assert!(
        makefile.contains("-rc"),
        "explicit prerelease not applied: {makefile}"
    );
}

/// A project at 1.0.0 whose Makefile the user edited, with 1.1.0 changing it too.
fn project_with_conflict(name: &str) -> (PathBuf, PathBuf, &'static str) {
    let repo = make_template_repo(name);
    let project = tmp_dir(&format!("{name}-project"));
    let cache = isolated_cache(name);
    init_project(&repo, &project, &cache);
    add_template_v110(&repo);
    let local_edit = "build:\n\tgo build -tags local ./...";
    fs::write(project.join("Makefile"), local_edit).unwrap();
    (project, cache, local_edit)
}

#[test]
fn on_conflict_skip_keeps_local_file_and_records_version() {
    let (project, cache, local_edit) = project_with_conflict("on-conflict-skip");

    let output = run_tekton(
        &["update", "--yes", "--no-hooks", "--on-conflict", "skip"],
        &project,
        &cache,
    );

    assert_success(&output, "update --on-conflict skip");
    assert_eq!(
        fs::read_to_string(project.join("Makefile")).unwrap(),
        local_edit
    );
    let project_toml = fs::read_to_string(project.join("project.toml")).unwrap();
    assert!(
        project_toml.contains("version = \"1.1.0\""),
        "{project_toml}"
    );
}

#[test]
fn on_conflict_theirs_overwrites_local_file() {
    let (project, cache, _) = project_with_conflict("on-conflict-theirs");

    let output = run_tekton(
        &["update", "--yes", "--no-hooks", "--on-conflict", "theirs"],
        &project,
        &cache,
    );

    assert_success(&output, "update --on-conflict theirs");
    let makefile = fs::read_to_string(project.join("Makefile")).unwrap();
    assert!(
        makefile.contains("-v"),
        "template version not applied: {makefile}"
    );
}

#[test]
fn update_var_supplies_new_variable_without_default() {
    let repo = make_template_repo("update-var");
    let project = tmp_dir("update-var-project");
    let cache = isolated_cache("update-var");
    init_project(&repo, &project, &cache);
    let template_toml = format!(
        "{BASE_TEMPLATE_TOML}\n[[variables]]\nname = \"team\"\ndescription = \"Owning team\"\n"
    );
    fs::remove_file(repo.join("files/Makefile")).unwrap();
    release(
        &repo,
        "1.1.0",
        &[
            ("template.toml", &template_toml),
            ("files/Makefile.j2", "# owner: {{ team }}"),
        ],
    );

    let without = run_tekton(&["update", "--yes", "--no-hooks"], &project, &cache);
    assert!(
        !without.status.success(),
        "a variable without default must be required"
    );
    let stderr = String::from_utf8_lossy(&without.stderr);
    assert!(
        stderr.contains("team"),
        "error must name the variable: {stderr}"
    );

    let with = run_tekton(
        &["update", "--yes", "--no-hooks", "--var", "team=payments"],
        &project,
        &cache,
    );
    assert_success(&with, "update --var");
    assert_eq!(
        fs::read_to_string(project.join("Makefile")).unwrap(),
        "# owner: payments"
    );
    let project_toml = fs::read_to_string(project.join("project.toml")).unwrap();
    assert!(
        project_toml.contains("team = \"payments\""),
        "{project_toml}"
    );
}

#[test]
fn diff_exit_codes_separate_updates_from_errors() {
    let repo = make_template_repo("diff-exit");
    let project = tmp_dir("diff-exit-project");
    let cache = isolated_cache("diff-exit");
    init_project(&repo, &project, &cache);

    let up_to_date = run_tekton(&["diff"], &project, &cache);
    assert_eq!(up_to_date.status.code(), Some(0));

    add_template_v110(&repo);
    let update_available = run_tekton(&["diff"], &project, &cache);
    assert_eq!(update_available.status.code(), Some(1));

    let not_a_project = run_tekton(&["diff"], &tmp_dir("diff-exit-empty"), &cache);
    assert_eq!(not_a_project.status.code(), Some(2));
}

#[test]
fn dry_run_is_allowed_on_dirty_tree() {
    let repo = make_template_repo("dry-run-dirty");
    let project = tmp_dir("dry-run-dirty-project");
    let cache = isolated_cache("dry-run-dirty");
    init_project(&repo, &project, &cache);
    git(&project, &["init", "-q"]);
    add_template_v110(&repo);

    let dry_run = run_tekton(&["update", "--dry-run", "--yes"], &project, &cache);
    assert_success(&dry_run, "update --dry-run on a dirty tree");

    let real = run_tekton(&["update", "--yes", "--no-hooks"], &project, &cache);
    assert!(
        !real.status.success(),
        "a real update must still refuse a dirty tree"
    );
}

#[test]
fn update_var_changing_existing_value_is_not_a_conflict() {
    let repo = tmp_dir("repo-var-change");
    git(&repo, &["init"]);
    git(&repo, &["checkout", "-b", "main"]);
    release(
        &repo,
        "1.0.0",
        &[
            ("template.toml", BASE_TEMPLATE_TOML),
            ("files/Makefile.j2", "svc={{ service_name }}"),
        ],
    );
    let project = tmp_dir("var-change-project");
    let cache = isolated_cache("var-change");
    init_project(&repo, &project, &cache);
    release(
        &repo,
        "1.1.0",
        &[("files/Makefile.j2", "svc={{ service_name }} v2")],
    );

    let output = run_tekton(
        &[
            "update",
            "--yes",
            "--no-hooks",
            "--var",
            "service_name=billing",
        ],
        &project,
        &cache,
    );

    assert_success(&output, "update --var on an existing variable");
    assert_eq!(
        fs::read_to_string(project.join("Makefile")).unwrap(),
        "svc=billing v2"
    );
}
