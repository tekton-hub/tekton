use serde::Deserialize;

#[derive(Debug, Deserialize, Clone)]
pub struct Hook {
    pub name: String,
    pub exec: String,
    #[serde(default)]
    pub args: Vec<String>,
}

#[derive(Debug, Deserialize, Default)]
pub struct HookFile {
    #[serde(default)]
    pub hooks: Vec<Hook>,
}
