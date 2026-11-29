use std::collections::HashMap;
use std::path::Path;

use crate::constants::NETRC_FILE;

#[derive(Debug, Clone)]
pub struct Credential {
    pub login: String,
    pub password: String,
}

pub fn find(hostname: &str, netrc_path: Option<&str>) -> Option<Credential> {
    let path = resolve_path(netrc_path)?;
    let content = std::fs::read_to_string(&path).ok()?;
    parse(&content).remove(hostname)
}

fn resolve_path(override_path: Option<&str>) -> Option<std::path::PathBuf> {
    if let Some(p) = override_path {
        return Some(Path::new(p).to_path_buf());
    }
    dirs::home_dir().map(|h| h.join(NETRC_FILE))
}

fn parse(content: &str) -> HashMap<String, Credential> {
    let mut result = HashMap::new();
    let tokens: Vec<&str> = content.split_whitespace().collect();
    let mut i = 0;

    while i < tokens.len() {
        if tokens[i] != "machine" {
            i += 1;
            continue;
        }
        i += 1;
        if i >= tokens.len() {
            break;
        }
        let machine = tokens[i].to_string();
        i += 1;

        let mut login = None;
        let mut password = None;

        while i < tokens.len() && tokens[i] != "machine" && tokens[i] != "default" {
            match tokens[i] {
                "login" => {
                    i += 1;
                    if i < tokens.len() {
                        login = Some(tokens[i].to_string());
                    }
                }
                "password" => {
                    i += 1;
                    if i < tokens.len() {
                        password = Some(tokens[i].to_string());
                    }
                }
                _ => {}
            }
            i += 1;
        }

        if let (Some(login), Some(password)) = (login, password) {
            result.insert(machine, Credential { login, password });
        }
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_single_machine() {
        let content = "machine github.com\n  login oauth2\n  password ghp_xxx";
        let creds = parse(content);
        let c = creds.get("github.com").unwrap();
        assert_eq!(c.login, "oauth2");
        assert_eq!(c.password, "ghp_xxx");
    }

    #[test]
    fn parses_multiple_machines() {
        let content =
            "machine github.com login u1 password p1\nmachine gitlab.com login u2 password p2";
        let creds = parse(content);
        assert!(creds.contains_key("github.com"));
        assert!(creds.contains_key("gitlab.com"));
    }

    #[test]
    fn returns_none_for_unknown_host() {
        let content = "machine github.com login u password p";
        let creds = parse(content);
        assert!(!creds.contains_key("unknown.com"));
    }
}
