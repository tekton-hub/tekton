// File names
pub const TEMPLATE_TOML: &str = "template.toml";
pub const GIT_DIR: &str = ".git";
/// `version` recorded in project.toml for projects created from a local template.
pub const LOCAL_VERSION: &str = "local";
pub const PROJECT_TOML: &str = "project.toml";
pub const MIGRATION_MD: &str = "migration.md";
pub const CONFIG_TOML: &str = "config.toml";
pub const NETRC_FILE: &str = ".netrc";

// Hook file names
pub const PRE_INIT_HOOKS: &str = "pre-init-hooks.toml";
pub const POST_INIT_HOOKS: &str = "post-init-hooks.toml";
pub const PRE_UPDATE_HOOKS: &str = "pre-update-hooks.toml";
pub const POST_UPDATE_HOOKS: &str = "post-update-hooks.toml";

// Directory names
pub const APP_NAME: &str = "tekton";
pub const FILES_DIR: &str = "files";
pub const CACHE_TEMPLATES_DIR: &str = "templates";
pub const CACHE_REGISTRIES_DIR: &str = "registries";

// Template file extensions
pub const JINJA_EXT: &str = "j2";
pub const JINJA_ALT_EXT: &str = "jinja";

// Environment variables
pub const ENV_TEKTON_TOKEN: &str = "TEKTON_TOKEN";
pub const ENV_TEKTON_TOKEN_HOST: &str = "TEKTON_TOKEN_HOST";
pub const ENV_TEKTON_NETRC: &str = "TEKTON_NETRC";
pub const ENV_TEKTON_REGISTRY_URL: &str = "TEKTON_REGISTRY_URL";
pub const ENV_GIT_TERMINAL_PROMPT: &str = "GIT_TERMINAL_PROMPT";
pub const ENV_TEKTON_VAR_PREFIX: &str = "TEKTON_VAR_";

// Git
pub const GIT_TAG_PEELING_SUFFIX: &str = "^{}";
pub const GIT_CLONE_DEPTH: &str = "1";
pub const GIT_SOURCE_PREFIX: &str = "git+";

// Migration separator width
pub const MIGRATION_SEPARATOR_WIDTH: usize = 60;

pub fn xdg_cache_dir() -> std::path::PathBuf {
    if let Ok(dir) = std::env::var("XDG_CACHE_HOME")
        && !dir.is_empty()
    {
        return std::path::PathBuf::from(dir);
    }
    dirs::home_dir()
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join(".cache")
}
