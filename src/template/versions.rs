//! Which template versions tekton picks: the single home of the rule that
//! prerelease tags (`2.0.0-rc.1`) are never chosen implicitly.

use std::cmp::Ordering;

use semver::Version;

/// The newest stable version; prereleases are only used when asked for by
/// name, e.g. with `--version`. Versions are compared by semver precedence,
/// which ignores build metadata (`1.0.0+b1` and `1.0.0+b2` are the same release).
pub fn latest_stable(all: &[Version]) -> Option<&Version> {
    all.iter()
        .filter(|v| v.pre.is_empty())
        .max_by(|a, b| a.cmp_precedence(b))
}

/// The version a plain `update` or `diff` targets: the latest stable one. A
/// project already on a prerelease, with no stable release yet, stays where it
/// is (up to date) rather than erroring.
pub fn default_target(all: &[Version], current: &Version) -> Option<Version> {
    latest_stable(all)
        .cloned()
        .or_else(|| (!current.pre.is_empty()).then(|| current.clone()))
}

/// The versions an update from `from` to `to` steps through, in order:
/// stable versions after `from` up to `to`, plus `to` itself even if it is
/// an explicitly requested prerelease.
pub fn update_steps(all: &[Version], from: &Version, to: &Version) -> Vec<Version> {
    let mut steps: Vec<Version> = all
        .iter()
        .filter(|v| {
            let after_from = v.cmp_precedence(from) == Ordering::Greater;
            let up_to_target = v.cmp_precedence(to) != Ordering::Greater;
            let is_target = v.cmp_precedence(to) == Ordering::Equal;
            after_from && up_to_target && (v.pre.is_empty() || is_target)
        })
        .cloned()
        .collect();
    // One step per release: among tags differing only in build metadata keep
    // `to` itself if present, so the last step is exactly the requested tag.
    steps.sort_by(|a, b| a.cmp_precedence(b).then_with(|| (b == to).cmp(&(a == to))));
    steps.dedup_by(|later, kept| later.cmp_precedence(kept) == Ordering::Equal);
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
    fn prerelease_project_without_stable_release_targets_itself() {
        let all = versions(&["1.0.0-rc.1", "1.0.0-rc.2"]);
        assert_eq!(default_target(&all, &all[0]), Some(all[0].clone()));
        assert_eq!(
            default_target(&all, &Version::parse("0.9.0").unwrap()),
            None
        );
    }

    #[test]
    fn build_metadata_does_not_create_extra_steps() {
        let all = versions(&["1.0.0", "1.1.0+b1", "1.1.0+b2"]);
        let target = latest_stable(&all).unwrap().clone();
        let steps = update_steps(&all, &all[0], &target);
        assert_eq!(steps, vec![target]);
    }

    #[test]
    fn steps_skip_intermediate_prereleases_but_keep_requested_target() {
        let all = versions(&["1.0.0", "1.1.0-rc.1", "1.1.0", "2.0.0-rc.1"]);
        let target = Version::parse("2.0.0-rc.1").unwrap();
        let steps = update_steps(&all, &all[0], &target);
        assert_eq!(steps, versions(&["1.1.0", "2.0.0-rc.1"]));
    }
}
