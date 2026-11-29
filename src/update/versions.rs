use anyhow::Result;
use semver::Version;

use crate::template::{GitSource, source};

pub fn between(source_url: &GitSource, from: &Version, to: &Version) -> Result<Vec<Version>> {
    let all = source::available_versions(source_url)?;

    let intermediate: Vec<Version> = all.into_iter().filter(|v| v > from && v <= to).collect();

    Ok(intermediate)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ver(s: &str) -> Version {
        Version::parse(s).unwrap()
    }

    #[test]
    fn filters_versions_between_bounds() {
        let from = ver("1.1.0");
        let to = ver("1.3.0");
        let versions = vec![
            ver("1.0.0"),
            ver("1.1.0"),
            ver("1.2.0"),
            ver("1.3.0"),
            ver("1.4.0"),
        ];
        let result: Vec<Version> = versions
            .into_iter()
            .filter(|v| v > &from && v <= &to)
            .collect();
        assert_eq!(result, vec![ver("1.2.0"), ver("1.3.0")]);
    }

    #[test]
    fn includes_target_version() {
        let from = ver("1.0.0");
        let to = ver("1.2.0");
        let versions = vec![ver("1.0.0"), ver("1.1.0"), ver("1.2.0")];
        let result: Vec<Version> = versions
            .into_iter()
            .filter(|v| v > &from && v <= &to)
            .collect();
        assert!(result.contains(&ver("1.2.0")));
    }
}
