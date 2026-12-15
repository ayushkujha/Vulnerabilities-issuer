# Configuration Reference

The executable loads a small TOML configuration for the database path and local API port. Other configuration sections described in earlier drafts are not supported yet; unknown keys are rejected so settings are not silently ignored.

Configuration files are loaded in this order, with later values overriding earlier ones:

1. `~/.config/bugraiser/config.toml` (user)
2. `./bugraiser.toml` (project)
3. The file selected by `--config <path>` or `BUGRAISER_CONFIG` (when supplied, this file is used by itself)
4. `BUGRAISER_DATABASE` and `BUGRAISER_PORT` (the API token is accepted only through `BUGRAISER_API_TOKEN`, never from a config file)

Never put tokens in config files. Use environment variables or your OS keychain.

```toml
version = 1

[storage]
path = "~/.local/share/bugraiser/findings.db"

[api]
port = 3000
```

Currently supported keys are `version`, `storage.path`, `api.port`, and `safety.responsible_use_accepted` (a date written by `bugraiser init --accept-responsible-use`; `scan site` refuses to run without it). `storage.path` may begin with `~/` and is expanded to the current user's home directory. Relative paths are resolved from the current working directory. The file is limited to 64 KiB and must set `version = 1`.

## CLI commands

Every command and its options are listed in [COMMANDS.md](COMMANDS.md).

The global flags are `--config <path>` and `--version`; with no command, `bugraiser` opens an interactive home screen in a terminal and prints help otherwise. Set `NO_COLOR=1` to turn off colours. Diagnostics (HTTP requests, external tool runs, API requests) go to stderr when `RUST_LOG` is set, for example `RUST_LOG=bugraiser=debug`; headers and tokens are never logged.

## Environment variables for network features

| Variable | Used by |
|---|---|
| `BUGRAISER_GITHUB_TOKEN` (or `GITHUB_TOKEN`) | `disclosure raise` (required) and GitHub lookups (optional, raises rate limits). Use a fine-grained token: "Repository security advisories: write" for private reports, "Issues: write" for public bug issues. |
| `BUGRAISER_GITLAB_TOKEN`, `BUGRAISER_GITLAB_URL` | GitLab channels; the URL defaults to `https://gitlab.com`. The token needs the `api` scope. |
| `BUGRAISER_FORGEJO_TOKEN`, `BUGRAISER_FORGEJO_URL` | `codeberg-issue`; the URL defaults to `https://codeberg.org` and may name another Forgejo or Gitea instance. |
| `BUGRAISER_BUGZILLA_URL`, `BUGRAISER_BUGZILLA_API_KEY`, `BUGRAISER_BUGZILLA_SECURITY_GROUP`, `BUGRAISER_BUGZILLA_VERSION` | `bugzilla` channel (Bugzilla 5 REST API). The security group is required for security findings; the version defaults to `unspecified`. |
| `BUGRAISER_JIRA_URL`, `BUGRAISER_JIRA_TOKEN`, `BUGRAISER_JIRA_EMAIL`, `BUGRAISER_JIRA_SECURITY_LEVEL`, `BUGRAISER_JIRA_ISSUE_TYPE` | `jira` channel (REST API v2). With `BUGRAISER_JIRA_EMAIL` the token is a Jira Cloud API token; without it, a Data Center personal access token. The security level is required for security findings; the issue type defaults to `Bug`. |
| `BUGRAISER_EVIDENCE_KEY` | 64 hex characters (`findings evidence new-key`). New evidence is sealed with AES-256-GCM and bound to its finding; sealed evidence cannot be exported without the key. |
| `BUGRAISER_API_TOKEN` | Optional operator token for `serve` (reviewer rights) when API users exist; required otherwise. |

External tools run with a cleared environment: only `PATH`, home and temporary-directory variables, locale, and proxy settings are passed, so tokens are never inherited by Semgrep, Trivy, or gitleaks.

## Tokens and permissions

- GitHub: use a fine-grained token with only the scopes you need. External reporters normally use Private Vulnerability Reporting through the web flow, which the tool opens for you; API write access to someone else's repository is usually not available and not needed.
- Never commit tokens. The repo ships a `gitleaks` pre-commit hook.
