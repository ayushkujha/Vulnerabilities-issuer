# Command Reference

Every `bugraiser` command. `bugraiser <command> --help` prints the same options from the program itself. Environment variables, tokens, and the configuration file are covered in [CONFIGURATION.md](CONFIGURATION.md).

`<ID>` is a finding ID. The first 8 characters, as `findings list` shows them, are enough: any start of at least 4 characters works if it matches only one finding, and an ambiguous start is refused rather than guessed. The local API takes full IDs only.

## Getting started

| Command | What it does |
|---|---|
| `bugraiser` | Opens the interactive home screen in a terminal; prints help otherwise |
| `bugraiser --help`, `bugraiser <command> --help` | Help for everything, or for one command |
| `bugraiser --version` | Version |
| `--config <PATH>` | Uses this configuration file (works with any command) |
| `bugraiser init --accept-responsible-use [--project]` | Shows the responsible-use rules and writes a configuration recording acceptance; `--project` writes `./bugraiser.toml` |
| `bugraiser stop` | Aborts every running scan that uses the same database (between files, requests, and while external tools run) |

In the home screen, type any command below, with or without a leading `/`. It also takes `/help` (or `?`), `/status`, `/clear`, and `/quit` (or `exit`, `q`).

## Scanning

Results enter the review queue as `needs-review`.

| Command | What it does |
|---|---|
| `scan repo <PATH>` | Checks lockfiles against OSV and looks for committed secrets |
| &nbsp;&nbsp;`--offline` | Keeps package names on your machine; only the secret scan runs |
| &nbsp;&nbsp;`--tool semgrep\|trivy\|gitleaks` | Also runs an external tool; repeat the flag for more than one |
| &nbsp;&nbsp;`--semgrep-config <RULES>` | Semgrep rules to use (default `p/default`) |
| &nbsp;&nbsp;`--min-confidence <0-1>` | Drops results below this confidence |
| `scan site <URL> --authorization <FILE> [--active]` | TLS certificate and passive website checks inside an authorization scope; `--active` adds the reflection probe and needs `allow_active = true` in the authorization file |
| `scan host` | Installed pip, global npm, cargo, and Debian/Ubuntu/Alpine/AlmaLinux/Rocky system packages against OSV |
| `scan sbom <FILE>` | Packages in a CycloneDX or SPDX JSON SBOM against OSV |
| `scan plugin <MANIFEST> <PATH>` | Runs an external plugin ([PLUGIN_GUIDE.md](PLUGIN_GUIDE.md)) over a local path |
| `authorization check <FILE> <TARGET>` | Checks whether an authorization file covers a target |
| `sbom export <PATH> --output <FILE>` | Writes a CycloneDX 1.5 JSON SBOM of the lockfiles under a path |

`scan host`, `scan sbom`, and `scan plugin` also take `--min-confidence`.

## Reviewing findings

| Command | What it does |
|---|---|
| `review` | Steps through the findings that need review and records a decision for each |
| `findings list [--limit 50] [--offset 0]` | A table with 8-character IDs in a terminal; full IDs separated by `\|` when piped |
| `findings show <ID>` | Every field of a finding and its audit trail |
| `findings review <ID> approved\|rejected\|duplicate\|false-positive` | Records a decision without prompts, for scripts; a finding is reviewed once |
| `findings verify <ID> [--authorization <FILE>]` | Re-runs the check that produced a finding (OSV, secrets, website) and records whether it reproduced |
| `findings add --title <T> --target <T> --scanner <S>` | Adds a finding by hand. Optional: `--component`, `--severity`, `--kind vulnerability\|hardening\|bug` (only bugs may go to public issues), `--details`, `--reference` (repeatable), `--cvss-vector` |
| `intel lookup <CVE, GHSA, or OSV ID>` | Advisory details with CVSS, EPSS, and CISA KEV status |
| `intel duplicates` | Stored findings that look like the same issue |

## Reports and disclosure

| Command | What it does |
|---|---|
| `disclosure route <ID>` | Reporting channels in disclosure-policy order, from `--repository OWNER/REPO`, `--gitlab-project GROUP/PROJECT`, `--package ECOSYSTEM:NAME` (crates.io, npm, PyPI, RubyGems, Packagist, or Go), and `--site <URL>` |
| `disclosure duplicates <ID> --repository OWNER/REPO` | Existing advisories and issues that may already cover a finding |
| `findings report <ID> security\|bug\|website --output <FILE>` | A local report draft to complete |
| `findings github-private-handoff <ID> --repository OWNER/REPO` | Prints the link to GitHub's private vulnerability reporting form, for you to fill in with your reviewed draft; nothing is sent |
| `disclosure raise <ID> --channel <CHANNEL> --report <FILE>` | Sends a completed report for an approved finding. **A dry run unless `--confirm` is given.** Also takes `--repository`, `--to <EMAIL>`, and `--output <FILE.eml>` |
| `findings mark <ID> submitted\|acknowledged\|fixed\|disclosed` | Records disclosure progress after approval |
| `disclosure status` | Follow-up (day 7) and disclosure (day 90) dates for submitted findings |
| `disclosure advisory <ID> --output <FILE>` | A public advisory draft, allowed once a finding is fixed, disclosed, or past its 90-day deadline |

Channels for `--channel`:

| Channel | Where the report goes |
|---|---|
| `github-private` | GitHub private vulnerability reporting |
| `gitlab-confidential` | A confidential GitLab issue, visible only to project members |
| `email` | An unsent `.eml` draft for you to send from your own mail client |
| `bugzilla` | A Bugzilla bug; security findings need `BUGRAISER_BUGZILLA_SECURITY_GROUP` |
| `jira` | A Jira issue; security findings need `BUGRAISER_JIRA_SECURITY_LEVEL` |
| `github-issue`, `gitlab-issue`, `codeberg-issue` | A public issue, for non-security bugs only |

`--repository` takes OWNER/REPOSITORY, GROUP/PROJECT for GitLab, PRODUCT/COMPONENT for Bugzilla, or a Jira project key.

## Evidence

| Command | What it does |
|---|---|
| `findings evidence add <ID> <FILE>` | Attaches redacted text evidence |
| `findings evidence list <ID>` | Lists a finding's evidence |
| `findings evidence export <EVIDENCE_ID> <FILE>` | Writes one piece of evidence to a file (the evidence ID must be given in full) |
| `findings evidence purge <ID>` | Deletes a finding's evidence |
| `findings evidence expire --older-than-days <N>` | Deletes old evidence, for scheduled retention |
| `findings evidence new-key` | Prints a new key for `BUGRAISER_EVIDENCE_KEY` |

## Import and export

`findings import-json <FILE>`, `findings export-json <FILE>`, `findings import-sarif <FILE>`, and `findings export-sarif <FILE>`. See [IMPORT_EXPORT.md](IMPORT_EXPORT.md).

## Audit log

| Command | What it does |
|---|---|
| `audit verify [--expected <HASH>]` | Detects edited or deleted audit entries; with `--expected`, also a rewritten chain |
| `audit head` | Prints the latest audit hash, to record outside the database |

## Local API

| Command | What it does |
|---|---|
| `serve` | Starts the loopback-only API ([API.md](API.md)); needs `BUGRAISER_API_TOKEN` or an API user |
| `users add <NAME> --role viewer\|reviewer` | Creates an API user; the token is shown once and only its hash is stored |
| `users list`, `users revoke <NAME>` | Lists or revokes API users |
