use crate::constants::{ENV_TEKTON_NETRC, ENV_TEKTON_TOKEN};

pub struct AuthEnv {
    pub token: Option<String>,
    pub netrc_path: Option<String>,
}

pub fn from_env() -> AuthEnv {
    AuthEnv {
        token: std::env::var(ENV_TEKTON_TOKEN).ok(),
        netrc_path: std::env::var(ENV_TEKTON_NETRC).ok(),
    }
}
