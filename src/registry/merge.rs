use super::types::{Registry, TemplateEntry};

pub fn merge(registries: Vec<Registry>) -> Vec<TemplateEntry> {
    let mut seen = std::collections::HashSet::new();
    let mut result = Vec::new();

    for registry in registries {
        for entry in registry.templates {
            if seen.insert(entry.name.clone()) {
                result.push(entry);
            }
        }
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_registry(names: &[&str]) -> Registry {
        Registry {
            templates: names
                .iter()
                .map(|n| TemplateEntry {
                    name: n.to_string(),
                    description: String::new(),
                    latest_version: "1.0.0".to_string(),
                    source: String::new(),
                    changelog_url: None,
                })
                .collect(),
        }
    }

    #[test]
    fn first_registry_wins_on_duplicate() {
        let r1 = make_registry(&["go-service", "python-worker"]);
        let r2 = make_registry(&["go-service", "rust-grpc"]);
        let merged = merge(vec![r1, r2]);
        assert_eq!(merged.len(), 3);
        assert_eq!(merged[0].name, "go-service");
        assert_eq!(merged[2].name, "rust-grpc");
    }

    #[test]
    fn empty_registries_produce_empty_result() {
        let merged = merge(vec![]);
        assert!(merged.is_empty());
    }
}
