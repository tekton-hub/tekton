# tekton

**tekton** creates new projects from versioned git-hosted templates and keeps them up to date as templates evolve — without overwriting files that belong to the team.

A platform team publishes templates as git repositories with semver tags. Developers create new services with `tekton init`. When the platform team releases a new version, developers run `tekton update` to pull in the changes. Only files explicitly declared as platform-owned are ever modified.

## Features

- **Project generation** — create a project from any git-hosted template in one command
- **Controlled updates** — pull upstream template changes into existing projects; only platform-owned files are touched
- **Versioned templates** — templates are plain git repositories tagged with semver; every version is independently fetchable
- **Interactive variables** — free text, select from a list, or regex-validated input; all overridable with `--var`
- **Hooks** — run arbitrary commands before and after init or update
- **Migration notes** — per-version `migration.md` shown automatically during update
- **Registries** — share a catalog of templates across a team or organisation
- **Local cache** — cloned templates and version lists are cached; no repeated network calls

## Contents

- [Installation](#installation)
- [Quick Start](#quick-start)
- [Commands](#commands)
  - [tekton init](#tekton-init-template-directory)
  - [tekton update](#tekton-update)
  - [tekton diff](#tekton-diff)
  - [tekton status](#tekton-status)
  - [tekton list](#tekton-list)
  - [tekton versions](#tekton-versions-template)
  - [tekton extract](#tekton-extract-source-output)
  - [tekton config](#tekton-config)
- [Configuration](#configuration)
  - [Registries](#registries)
  - [Authentication](#authentication)
- [Authoring Templates](#authoring-templates)
  - [Repository Layout](#repository-layout)
  - [template.toml](#templatetoml)
  - [Variables](#variables)
  - [Template Files](#template-files)
  - [Dynamic Paths](#dynamic-paths)
  - [Publishing Versions](#publishing-versions)
  - [Hooks](#hooks)
  - [migration.md](#migrationmd)
  - [Local Development](#local-development)
- [project.toml](#projecttoml)
- [Update Workflow](#update-workflow)
- [Cache](#cache)

## Installation

```
cargo install tekton-cli
```

Or from the git repository:

```
cargo install --git https://github.com/tekton-hub/tekton
```

Or build from source:

```
git clone https://github.com/tekton-hub/tekton
cd tekton
cargo build --release
cp target/release/tekton ~/.local/bin/
```

## Quick Start

Create a config file:

```
tekton config init
```

Edit `~/.config/tekton/config.toml` to add a registry or an inline template:

```toml
[[templates]]
name = "go-service"
source = "git+https://github.com/tekton-hub/go-service"
description = "Go HTTP service with CI and Dockerfile"
```

Scaffold a new project:

```
tekton init go-service ./payment-service
```

Or use a template URL directly, without configuring anything:

```
tekton init --source https://github.com/tekton-hub/go-service ./payment-service
```

Check for updates later:

```
cd payment-service
tekton diff
tekton update
```

## Commands

### `tekton init [TEMPLATE] [DIRECTORY]`

Create a new project from a template. `DIRECTORY` defaults to the current directory.

```
tekton init go-service ./payment-service
tekton init go-service ./payment-service --var service_name=payments --var go_version=1.23
tekton init --source https://github.com/tekton-hub/go-service ./payment-service
tekton init --source https://github.com/tekton-hub/go-service --force ./existing-dir
```

| Flag | Description |
|------|-------------|
| `--source URL` | Use a git URL or local path directly, bypassing the registry |
| `--var KEY=VALUE` | Override a template variable (repeatable) |
| `--version VERSION` | Use a specific version instead of the latest |
| `--force` | Initialize into a non-empty directory: platform files are overwritten, other existing files are kept |
| `--no-hooks` | Skip pre- and post-init hooks |

When `--source` is given and `TEMPLATE` is omitted, the name is read from the template's own `template.toml`.

A local path can be used as source for development and testing:

```
tekton init --source ./my-template ./my-project
tekton init --source /home/user/templates/go-service ./my-project
```

Projects created from a local source get `version = "local"` in `project.toml` and cannot be updated with `tekton update`.

### `tekton update`

Apply template updates to the project in the current directory. Reads `project.toml` to find the template source and current version, then applies all intermediate versions in order.

```
tekton update
tekton update --yes
tekton update --dry-run
```

| Flag | Description |
|------|-------------|
| `--yes` | Apply without any prompts (for CI); see below |
| `--dry-run` | Show a unified diff of all changes without applying anything |
| `--version VERSION` | Update to a specific version instead of the latest |
| `--var KEY=VALUE` | Set a template variable (repeatable); saved to `project.toml` |
| `--on-conflict POLICY` | Resolve locally modified platform files: `ask`, `fail`, `skip` (keep yours) or `theirs` (take the template's). Default: `ask` in a terminal, `fail` otherwise |
| `--no-hooks` | Skip pre- and post-update hooks |

Only files listed in `platform_files` are ever modified. Files you own are never touched unless they conflict with a platform file change, in which case you are prompted.

Each version is applied and recorded in `project.toml` one at a time, so an interrupted update leaves the project at the last fully applied version and can simply be re-run.

With `--yes`, or when no terminal is attached, `tekton update` never prompts:

- a variable introduced by a new template version takes its `default`; if it has none, the update fails and names the variable — pass it with `--var`;
- a platform file you modified locally stops the update before that version is written, listing the files (`--on-conflict=fail`); pass `--on-conflict=skip` or `--on-conflict=theirs` to resolve them without a terminal.

Without `--yes` and without a terminal, the update refuses to start.

### `tekton diff`

Show a unified diff of what would change on the next update without modifying any files.

```
tekton diff
```

Exit codes: `0` — up to date, `1` — a newer version is available (the diff is printed), `2` — error. A project created from a local template has nothing to diff and exits `0`.

### `tekton status`

Show the current template, version, source, and whether an update is available.

```
tekton status
```

Example output:

```
Template:  go-service
Source:    git+https://github.com/tekton-hub/go-service
Version:   1.2.0  →  1.3.0 available
```

### `tekton list`

List templates available from configured registries and inline template entries.

```
tekton list
tekton list --cached
```

| Flag | Description |
|------|-------------|
| `--cached` | Use cached data without fetching updates |
| `-x`, `--extended` | Show template source URL in addition to other columns |

### `tekton versions [TEMPLATE]`

Show all available versions of a template with release dates, newest first.

```
tekton versions go-service
tekton versions --source https://github.com/tekton-hub/go-service
tekton versions go-service --cached
```

| Flag | Description |
|------|-------------|
| `--source URL` | Use a git URL instead of looking up by name |
| `--cached` | Use cached data without fetching updates |

### `tekton extract SOURCE [OUTPUT]`

Convert an existing project into a tekton template interactively. `OUTPUT` defaults to `./template`.

```
tekton extract ./my-service
tekton extract ./my-service ./my-template
```

The command walks through the source directory, asks which values should become template variables (and what literal string to replace), then:

- Copies all files to `OUTPUT/files/` with a `.j2` extension
- Replaces specified literal values with `{{ variable_name }}` placeholders
- Generates a `template.toml` with the declared variables

Binary files are copied as-is without a `.j2` extension.

### `tekton config`

Manage the tekton configuration file.

```
tekton config init    # Create ~/.config/tekton/config.toml with commented defaults
tekton config path    # Print the path to the config file
```

`config init` fails if the file already exists.

## Configuration

The config file lives at `~/.config/tekton/config.toml`. Run `tekton config init` to create it with commented defaults, then edit as needed.

```toml
# Shared template registries (e.g. published by your platform team).
# Multiple registries are merged; the first registry wins on name conflicts.
[[registries]]
url = "https://raw.githubusercontent.com/tekton-hub/registry/main/registry.toml"

[[registries]]
url = "https://registry.example.com/tekton/registry.toml"

# Personal or team templates that don't need a registry.
[[templates]]
name = "go-service"
source = "git+https://github.com/tekton-hub/go-service"
description = "Go HTTP service with CI and Dockerfile"

[[templates]]
name = "python-service"
source = "git+git@github.com:tekton-hub/python-service.git"
description = "Python FastAPI service"

# How long to cache registry responses, in seconds. Default: 3600.
cache_ttl_seconds = 3600

# Enable or disable hook execution. Default: true.
hooks_enabled = true

# What to do when the working tree has uncommitted changes during update.
# abort (default) — refuse to update
# warn            — print a warning and continue
# ignore          — proceed silently
on_dirty_repo = "abort"

# Path to a .netrc file for registry authentication. Optional.
# netrc_path = "/home/user/.netrc"
```

### Registries

A registry is a TOML file hosted at a URL that lists available templates:

```toml
[[templates]]
name = "go-service"
source = "git+https://github.com/tekton-hub/go-service"
description = "Go HTTP service"
version = "1.4.2"

[[templates]]
name = "python-service"
source = "git+https://github.com/tekton-hub/python-service"
description = "Python FastAPI service"
version = "2.1.0"
```

Registry data is cached in `~/.cache/tekton/`. Data is always refreshed on each run; use `--cached` to skip the network.

### Authentication

tekton uses git for all template fetching, so any credentials already configured for git work automatically — SSH keys, git credential store, macOS Keychain, and so on.

Credentials embedded in a template source URL (`https://user:token@host/repo`) are used for that `init` only and are not saved to `project.toml`, which is meant to be committed. Later `tekton update` and `tekton diff` runs, including in CI, need git to find the credentials itself, e.g. through a credential helper or an SSH key. SSH user names (`ssh://git@host/repo`) are kept.

For private registry URLs (fetched over HTTPS), tekton reads credentials from the standard `~/.netrc` file. A custom path can be set with `netrc_path` in the config or the `TEKTON_NETRC` environment variable. A Bearer token can also be supplied via `TEKTON_TOKEN`; set `TEKTON_TOKEN_HOST` to send it only to that registry host (case-insensitive; a port is ignored). Credentials are only ever sent over `https`; a plain `http` registry is fetched anonymously, with a warning if credentials were configured.

## Authoring Templates

A template is a git repository with a specific layout. Versions are plain semver git tags (`1.0.0` or `v1.0.0`).

Use [tekton-hub/template](https://github.com/tekton-hub/template) as a starting point — it is a ready-to-use skeleton with all optional files included and commented.

### Repository Layout

```
my-template/
├── template.toml           # Required: metadata, variables, platform files
├── migration.md            # Optional: upgrade notes shown during update
├── files/                  # Required: files to scaffold
│   ├── go.mod.j2           # Jinja template — rendered, extension stripped
│   ├── main.go.j2
│   ├── Dockerfile          # Plain file — copied as-is
│   └── .github/
│       └── workflows/
│           └── ci.yml      # Platform-owned file
├── pre-init-hooks.toml     # Optional: run before files are applied
├── post-init-hooks.toml    # Optional: run after files are applied
├── pre-update-hooks.toml   # Optional: run before update
└── post-update-hooks.toml  # Optional: run after update
```

### template.toml

```toml
name = "go-service"
description = "Go HTTP service with CI and Dockerfile"

# Files owned by the platform team. Only these are updated by tekton update.
# Paths are relative to files/ and must match exactly.
platform_files = [
  ".github/workflows/ci.yml",
  "Dockerfile",
  ".golangci.yml",
]

# "extension" — render only .j2 / .jinja files (strip extension).
# "all"       — render every file in files/ through the template engine.
template_mode = "extension"

[[variables]]
name = "service_name"
description = "Service name (kebab-case, e.g. payment-service)"
default = "my-service"

[[variables]]
name = "go_module"
description = "Go module path (e.g. github.com/acme/payment-service)"
default = "github.com/acme/my-service"

[[variables]]
name = "go_version"
description = "Go toolchain version"
default = "1.22"

[[variables]]
name = "cloud"
description = "Target cloud provider"
choices = ["aws", "gcp", "azure"]

[[variables]]
name = "owner_team"
description = "Team that owns this service (lowercase letters and hyphens)"
validate = "^[a-z][a-z0-9-]*$"
validate_message = "must be lowercase letters, digits, and hyphens"
```

### Variables

Three prompt types are supported:

**Free text** (no constraints):
```toml
[[variables]]
name = "service_name"
description = "Name of the service"
default = "my-service"
```

**Select from a list** (`choices`):
```toml
[[variables]]
name = "log_level"
description = "Default log level"
default = "info"
choices = ["debug", "info", "warn", "error"]
```
Renders as an interactive selection menu. Arrows to navigate, Enter to confirm.

**Validated input** (`validate`):
```toml
[[variables]]
name = "port"
description = "Port the service listens on"
default = "8080"
validate = "^[0-9]{2,5}$"
validate_message = "must be a number between 10 and 99999"
```
Rejects invalid input and re-prompts. The `validate_message` field is optional; if omitted, the regex pattern is shown.

Variables are available in templates as `{{ variable_name }}` and persisted in `project.toml` for use during updates.

Override any variable non-interactively with `--var`:

```
tekton init go-service ./my-service --var service_name=payments --var cloud=aws
```

`--var` overrides are validated against `choices` and `validate` constraints.

### Template Files

Files in `files/` with a `.j2` or `.jinja` extension are rendered as Jinja2 templates; the extension is stripped in the output. Everything else is copied verbatim.

Example `go.mod.j2`:
```
module {{ go_module }}

go {{ go_version }}
```

Renders to `go.mod` with variables substituted.

With `template_mode = "all"`, every file is rendered regardless of extension.

### Dynamic Paths

Variable substitution also applies to file and directory names. A file named `cmd/{{ service_name }}/main.go.j2` in `files/` will be created at `cmd/payment-service/main.go` in the project.

```
files/
  cmd/{{ service_name }}/
    main.go.j2
  internal/{{ service_name }}/
    server.go.j2
```

Curly braces are valid filename characters on Linux and macOS. Windows is not supported for template authoring.

### Publishing Versions

Tag the repository with a plain semver tag:

```
git tag 1.2.0
git push origin 1.2.0
```

Both `1.2.0` and `v1.2.0` are recognised. tekton fetches versions with `git ls-remote` (no clone needed) and displays them with `tekton versions`.

Prerelease tags such as `2.0.0-rc.1` are never picked as the latest version and are skipped as intermediate update steps. Use them explicitly with `--version 2.0.0-rc.1`.

### Hooks

Hooks are TOML files that list shell commands to run at specific points. The `exec` field accepts a binary name from `PATH`, an absolute path, or a path relative to the template directory.

```toml
# post-init-hooks.toml
[[hooks]]
name = "initialise go modules"
exec = "go"
args = ["mod", "tidy"]

[[hooks]]
name = "generate config"
exec = "hooks/generate.sh"
args = ["--name", "{{ service_name }}"]
```

Hook arguments support `{{ variable_name }}` substitution. Variables are also available as `TEKTON_VAR_<NAME>` environment variables (uppercased).

Hook files and when they run:

| File | Runs |
|------|------|
| `pre-init-hooks.toml` | Before template files are applied (no variables yet) |
| `post-init-hooks.toml` | After template files are rendered and written |
| `pre-update-hooks.toml` | Before update diffs are applied |
| `post-update-hooks.toml` | After all update diffs are applied |

A non-zero exit code from any hook aborts the operation.

### Local Development

During template development you can use a local directory as the source — no git tags needed:

```
tekton init --source ./my-template ./test-project
```

After making changes to the template, delete the test project and re-init to see the result. Use `tekton extract` to bootstrap a template from an existing project.

### migration.md

If `migration.md` is present in the template root, its contents are displayed during `tekton update` after applying that version's changes. Use it to document manual steps required for the upgrade:

```markdown
## 2.0.0

- The `PORT` environment variable is now required. Add it to your deployment config.
- Remove the deprecated `HTTP_ADDR` variable.

## 1.3.0

No manual steps required.
```

## project.toml

`tekton init` writes a `project.toml` file to the project root. Do not edit it by hand.

```toml
[tekton]
template = "go-service"
version = "1.2.0"
source = "git+https://github.com/tekton-hub/go-service"

[vars]
service_name = "payment-service"
go_module = "github.com/acme/payment-service"
go_version = "1.22"
owner_team = "payments"
cloud = "aws"
```

This file is updated automatically on each `tekton update`. Commit it to your repository so all teammates and CI can use tekton.

## Update Workflow

When a new template version is released:

```
cd my-project
tekton diff          # review what would change
tekton update        # apply changes interactively
```

tekton applies every intermediate version in order. For each version:

1. Runs pre-update hooks.
2. Applies diffs to platform files.
3. Shows `migration.md` if present.
4. Runs post-update hooks.

File statuses shown during update:

| Symbol | Meaning |
|--------|---------|
| `~` (cyan) | Platform file updated by new template version |
| `=` (dim) | Platform file unchanged in this version |
| `!` (yellow) | You modified a platform file locally; tekton will ask what to do |
| `✎` (yellow) | This version has migration notes |

When a conflict is detected (you modified a platform file that also changed in the template), tekton prompts: accept the template change, skip the file, or view a unified diff.

## Cache

tekton caches data in `~/.cache/tekton/`:

| Path | Contents |
|------|----------|
| `~/.cache/tekton/registries/` | Registry responses (respects `cache_ttl_seconds`) |
| `~/.cache/tekton/templates/<name>/<version>/` | Cloned template files |
| `~/.cache/tekton/templates/<name>.version.toml` | Version list with dates |

Template files are cached permanently; registry and version data expires according to the configured TTL. Use `--cached` on `list` or `versions` to skip fetching and read from cache.
