use std::collections::HashMap;

use super::render::render_dir;
use super::types::TemplateMode;

fn tmp_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("tekton-test-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(dir: &std::path::Path, rel: &str, content: &str) {
    let path = dir.join(rel);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(path, content).unwrap();
}

fn read(dir: &std::path::Path, rel: &str) -> String {
    std::fs::read_to_string(dir.join(rel)).unwrap()
}

#[test]
fn renders_j2_files_and_strips_extension() {
    let src = tmp_dir("render-src-j2");
    let dst = tmp_dir("render-dst-j2");
    write(&src, "files/main.go.j2", "package {{ package_name }}");

    let mut vars = HashMap::new();
    vars.insert("package_name".to_string(), "payment".to_string());

    render_dir(&src, &dst, &vars, &TemplateMode::Extension, &[]).unwrap();

    assert_eq!(read(&dst, "main.go"), "package payment");
    assert!(!dst.join("main.go.j2").exists());
}

#[test]
fn copies_non_template_files_as_is_in_extension_mode() {
    let src = tmp_dir("render-src-copy");
    let dst = tmp_dir("render-dst-copy");
    write(&src, "files/Dockerfile", "FROM alpine");

    render_dir(&src, &dst, &HashMap::new(), &TemplateMode::Extension, &[]).unwrap();

    assert_eq!(read(&dst, "Dockerfile"), "FROM alpine");
}

#[test]
fn renders_all_files_in_all_mode() {
    let src = tmp_dir("render-src-all");
    let dst = tmp_dir("render-dst-all");
    write(&src, "files/config.yml", "name: {{ service_name }}");

    let mut vars = HashMap::new();
    vars.insert("service_name".to_string(), "my-svc".to_string());

    render_dir(&src, &dst, &vars, &TemplateMode::All, &[]).unwrap();

    assert_eq!(read(&dst, "config.yml"), "name: my-svc");
}

#[test]
fn renders_jinja_extension() {
    let src = tmp_dir("render-src-jinja");
    let dst = tmp_dir("render-dst-jinja");
    write(&src, "files/README.md.jinja", "# {{ title }}");

    let mut vars = HashMap::new();
    vars.insert("title".to_string(), "My Service".to_string());

    render_dir(&src, &dst, &vars, &TemplateMode::Extension, &[]).unwrap();

    assert_eq!(read(&dst, "README.md"), "# My Service");
}

#[cfg(unix)]
#[test]
fn rejects_symlink_loop_in_template() {
    let src = tmp_dir("render-src-symlink-loop");
    let dst = tmp_dir("render-dst-symlink-loop");
    write(&src, "files/README.md", "hello");
    std::os::unix::fs::symlink(src.join("files"), src.join("files/loop")).unwrap();

    let result = render_dir(&src, &dst, &HashMap::new(), &TemplateMode::Extension, &[]);

    assert!(result.is_err(), "symlink in template must be rejected");
}

#[test]
fn rejects_empty_dynamic_path_segment_rendering_to_root() {
    let src = tmp_dir("render-src-empty-segment");
    let dst = tmp_dir("render-dst-empty-segment");
    write(&src, "files/{{ missing }}/main.go", "package main");

    let result = render_dir(&src, &dst, &HashMap::new(), &TemplateMode::Extension, &[]);

    assert!(
        result.is_err(),
        "path rendering to '/main.go' must be rejected"
    );
}

#[test]
fn keeps_existing_user_files_but_overwrites_platform_files() {
    let src = tmp_dir("render-src-keep-existing");
    let dst = tmp_dir("render-dst-keep-existing");
    write(&src, "files/Makefile", "template makefile");
    write(&src, "files/README.md", "template readme");
    write(&dst, "Makefile", "user makefile");
    write(&dst, "README.md", "user readme");

    let platform_files = ["Makefile".to_string()];
    render_dir(
        &src,
        &dst,
        &HashMap::new(),
        &TemplateMode::Extension,
        &platform_files,
    )
    .unwrap();

    assert_eq!(read(&dst, "Makefile"), "template makefile");
    assert_eq!(read(&dst, "README.md"), "user readme");
}
