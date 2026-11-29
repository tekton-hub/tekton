//! Which template versions tekton picks: the single home of the rule that
//! prerelease tags (`2.0.0-rc.1`) are never chosen implicitly.

use semver::Version;

/// The newest stable version; prereleases are only used when asked for by
/// name, e.g. with `--version`.
pub fn latest_stable(all: &[Version]) -> Option<&Version> {
    all.iter().filter(|v| v.pre.is_empty()).max()
}

/// The versions an update from `from` to `to` steps through, in order:
/// stable versions after `from` up to `to`, plus `to` itself even if it is
/// an explicitly requested prerelease.
pub fn update_steps(all: &[Version], from: &Version, to: &Version) -> Vec<Version> {
    let mut steps: Vec<Version> = all
        .iter()
        .filter(|v| *v > from && *v <= to && (v.pre.is_empty() || *v == to))
        .cloned()
        .collect();
    steps.sort();
    steps.dedup();
    steps
}

#[cfg(test)]
mod tests {
    use super::*;

    fn versions(list: &[&str]) -> Vec<Version> {
        list.iter().map(|v| Version::parse(v).unwrap()).collect()
    }

    #[test]
    fn latest_stable_skips_prereleases() {
        let all = versions(&["1.0.0", "1.1.0", "1.2.0-rc.1"]);
        assert_eq!(latest_stable(&all).unwrap().to_string(), "1.1.0");
        assert!(latest_stable(&versions(&["1.0.0-rc.1"])).is_none());
    }

    #[test]
    fn steps_run_from_after_current_up_to_target() {
        let all = versions(&["1.0.0", "1.1.0", "1.2.0", "1.3.0", "1.4.0"]);
        let steps = update_steps(&all, &all[1], &all[3]);
        assert_eq!(steps, versions(&["1.2.0", "1.3.0"]));
    }

    #[test]
    fn steps_skip_intermediate_prereleases_but_keep_requested_target() {
        let all = versions(&["1.0.0", "1.1.0-rc.1", "1.1.0", "2.0.0-rc.1"]);
        let target = Version::parse("2.0.0-rc.1").unwrap();
        let steps = update_steps(&all, &all[0], &target);
        assert_eq!(steps, versions(&["1.1.0", "2.0.0-rc.1"]));
    }
}
