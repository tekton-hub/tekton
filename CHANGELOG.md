# Changelog

All notable changes to this project will be documented in this file.


## [unreleased](https://github.com/tekton-hub/tekton/compare/v1.1.0...HEAD) - XXXX-XX-XX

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

## [v1.1.0](https://github.com/tekton-hub/tekton/releases/tag/v1.1.0) - 2026-11-29

### Changes
- `tekton diff` exits `2` on errors, so CI can tell them apart from `1` (update available)
- `tekton update --dry-run` runs on a dirty working tree; only a real update checks `on_dirty_repo`
- `init --force` overwrites only platform files in a non-empty directory and keeps the user's other files, as documented
- Prerelease tags (`2.0.0-rc.1`) are no longer picked as the latest version or applied as intermediate update steps; request them with `--version`. A project on a prerelease with no stable release yet is reported as up to date, and tags differing only in build metadata count as one release

### New Features
- `tekton update --var KEY=VALUE` sets template variables, e.g. ones a new version introduces, without a terminal; changing an existing value re-renders the files that use it, and keys the template does not declare are warned about
- `tekton update --on-conflict ask|fail|skip|theirs` resolves locally modified platform files without prompting
- `TEKTON_TOKEN_HOST` restricts `TEKTON_TOKEN` to one registry host

### Bugfixes
- `tekton init` and `tekton versions` now cache registries they fetch, so `cache_ttl_seconds` is honored instead of fetching on every run
- `tekton diff` on a project created from a local template no longer fails with "invalid source"
- The conflict prompt says "delete" when the template removed a file you changed, and keeps the file on Enter
- `tekton versions --source` without a name no longer shows another source's cached versions, and concurrent runs no longer delete each other's temporary clones
- Relative hook paths resolved in the project directory work when the project path is relative
- `tekton extract` produces templates that render back to the source: only files containing a substituted value (or already named `*.j2`) become templates, existing `{{`, `{%` and `{#` are escaped, and trailing newlines are kept. Values are substituted in one pass (a value can no longer match inside another's placeholder), `template.toml` strings are fully escaped, and non-UTF-8 file extensions are kept
- Key the template cache by source URL, so a fork with the same template name and version no longer reuses the upstream's cached files. Templates cached by earlier versions are fetched again once
- Fall back to copying when the template cache is on a different filesystem than the temp directory, without ever leaving a half-written cache entry behind
- Apply each update step with its own version's `platform_files` and `template_mode`, not the latest version's; a file managed only by an intermediate version is no longer skipped, and the base is rendered as `init` rendered it

### Security
- Strip credentials embedded in a source URL before saving it to `project.toml` and from error messages (SSH user names are kept). Later updates need git's own credential setup; see README "Authentication"

### Build/Testing/Packaging
- Bump `actions/checkout` to v5 (Node 24)

---

## [v1.0.1](https://github.com/tekton-hub/tekton/releases/tag/v1.0.1) - 2026-11-29

### Changes
- `tekton update --yes`, or an update without a terminal, never prompts: new variables take their default, and a locally modified platform file stops the update before that version is written
- `tekton update` without a terminal and without `--yes` refuses to start instead of failing on the confirmation prompt
- `tekton init` without a terminal uses variable defaults instead of failing
- Symlinks are no longer supported inside templates
- Require Rust 1.88 to build (`rust-version` is now declared)

### Bugfixes
- Fix `tekton update` silently skipping all changes and still bumping the version when the current template version was not in the local cache (another machine, CI)
- Fix multi-step updates flagging untouched files as locally modified
- Record each applied version in `project.toml` immediately, so an interrupted update leaves the project consistent and can be re-run
- Fix variables added in a new template version rendering as empty
- Render platform files during update exactly as `init` does: respect `template_mode`, fail on template errors instead of writing raw template source, and compare contents as bytes. Plain files containing `{{ }}` that an earlier update rendered by mistake are now reported as locally modified; restore them by hand
- Never overwrite a local platform file that cannot be read
- Accept the documented `version` field in registry entries, and report failing registries instead of hiding their templates
- Resolve relative hook `exec` paths against the template directory, as documented

### Security
- Refuse template paths that leave the project: `..` or absolute `platform_files` entries, dynamic paths rendered from variables, and template names
- Refuse template paths into `.git`, which could plant git hooks that run on the next commit
- Refuse to read or write through symlinks, which could copy host files into the project or write outside it
- Send registry credentials only over https

### Build/Testing/Packaging
- Gate CI on `cargo fmt --check`, `cargo clippy -D warnings` and the declared minimum Rust version
- Add end-to-end tests for cold-cache, multi-step, non-interactive and interrupted updates and for path confinement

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
