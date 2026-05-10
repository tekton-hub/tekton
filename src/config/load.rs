use anyhow::{Context, Result};

use super::types::{Config, RegistryEntry};
use crate::constants::{APP_NAME, CONFIG_TOML, ENV_TEKTON_REGISTRY_URL};

pub fn load() -> Result<Config> {
    let path = config_path();

    if !path.exists() {
        return Ok(apply_env_overrides(Config::default()));
    }

    let content = std::fs::read_to_string(&path)
        .with_context(|| format!("failed to read config file: {}", path.display()))?;

    let config: Config =
        toml::from_str(&content).with_context(|| format!("invalid config: {}", path.display()))?;

    Ok(apply_env_overrides(config))
}

fn apply_env_overrides(mut config: Config) -> Config {
    if let Ok(url) = std::env::var(ENV_TEKTON_REGISTRY_URL) {
        config.registries.insert(0, RegistryEntry { url });
    }
    config
}

pub fn config_path() -> std::path::PathBuf {
    let config_home = std::env::var("XDG_CONFIG_HOME")
        .ok()
        .filter(|s| !s.is_empty())
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            dirs::home_dir()
                .unwrap_or_else(|| std::path::PathBuf::from("."))
                .join(".config")
        });
    config_home.join(APP_NAME).join(CONFIG_TOML)
}
