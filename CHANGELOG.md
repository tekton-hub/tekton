Changelog
=========

All notable changes to this project will be documented in this file.


## [unreleased](https://github.com/tekton-hub/tekton/releases/tag/vX.X.X) - XXXX-XX-XX

### Changes
_Changes of existing functionality_

### New Features

### Bugfixes
_For any bug fixes_

### Security
_Security vulnerabilities improvements_

### Build/Testing/Packaging
_All changes related to github actions, packages_

### Other
_Other cases_

---

## [v0.1.0](https://github.com/tekton-hub/tekton/releases/tag/v0.1.0) - 2026-03-15

### New Features
- `tekton init` — create a project from a versioned git-hosted template
- `tekton update` — apply upstream template changes to an existing project
- `tekton diff` — preview what would change on the next update
- `tekton list` — list templates from configured registries
- `tekton versions` — show available versions of a template with release dates
- `tekton config init` / `tekton config path` — manage the config file
- Variable prompts: free text, select from a list (`choices`), regex-validated input (`validate`)
- Hooks: `pre-init`, `post-init`, `pre-update`, `post-update`
- Registry support with configurable cache TTL
- Inline template entries in config (no registry required)
- Version cache with dates via `git clone --bare`
- `migration.md` displayed automatically during update
- XDG-compliant paths: `~/.config/tekton/` and `~/.cache/tekton/`
