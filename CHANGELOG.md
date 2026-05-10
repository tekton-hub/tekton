# Changelog

All notable changes to this project will be documented in this file.


## [unreleased](https://github.com/tekton-hub/tekton/compare/v1.0.0...HEAD) - XXXX-XX-XX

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

## [v1.0.0](https://github.com/tekton-hub/tekton/releases/tag/v1.0.0) - 2026-03-15

### New Features
- `tekton init` — create a project from a versioned git-hosted template
- `tekton update` — apply upstream template changes to an existing project
- `tekton diff` — preview what would change on the next update
- `tekton list` — list templates from configured registries
- `tekton versions` — show available versions of a template with release dates
- `tekton status` — show current template version and whether an update is available
- `tekton extract` — convert an existing project into a template interactively
- `tekton config init` / `tekton config path` — manage the config file
- Variable prompts: free text, select from a list (`choices`), regex-validated input (`validate`)
- Variable overrides via `--var key=value` flags and `TEKTON_VAR_*` environment variables
- Hooks: `pre-init`, `post-init`, `pre-update`, `post-update`; disable with `--no-hooks`
- Registry support with configurable cache TTL; override via `TEKTON_REGISTRY_URL`
- Inline template entries in config (no registry required)
- Version cache with dates via `git clone --bare`
- `migration.md` displayed automatically on init and each update step
- XDG-compliant paths: `~/.config/tekton/` and `~/.cache/tekton/`
- Authentication via `TEKTON_TOKEN` (Bearer) or `~/.netrc`
- Conflict resolution prompt when locally modified files are changed by a template update
- Dirty repo guard before update: configurable `on_dirty_repo` — `abort` / `warn` / `ignore`
- Multi-step update: intermediate versions applied in order, each with its own migration notes
- Template rendering modes: extension-based (`.j2` / `.jinja`) or all-files
- `--force` flag for `init` to allow non-empty target directories
- `--dry-run` and `--yes` flags for `update`
- Global `--verbose` flag for progress output
