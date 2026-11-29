use crate::constants::{ENV_TEKTON_NETRC, ENV_TEKTON_TOKEN, ENV_TEKTON_TOKEN_HOST};

pub struct AuthEnv {
    pub token: Option<String>,
    /// When set, `token` is sent only to this registry host.
    pub token_host: Option<String>,
    pub netrc_path: Option<String>,
}

pub fn from_env() -> AuthEnv {
    AuthEnv {
        token: std::env::var(ENV_TEKTON_TOKEN).ok(),
        token_host: std::env::var(ENV_TEKTON_TOKEN_HOST)
            .ok()
            .filter(|host| !host.is_empty()),
        netrc_path: std::env::var(ENV_TEKTON_NETRC).ok(),
    }
}
