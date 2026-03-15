use std::collections::HashMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct ProjectConfig {
    pub tekton: TektonSection,
    #[serde(default)]
    pub vars: HashMap<String, String>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct TektonSection {
    pub template: String,
    pub version: String,
    pub source: String,
}
