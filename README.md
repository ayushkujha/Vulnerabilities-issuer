<p align="center">
  <img src="assets/banner.svg" alt="BugRaiser: find, review, and responsibly report vulnerabilities" width="820">
</p>

# BugRaiser

An open-source tool that helps you **find, verify, and, responsibly report** vulnerabilities and bugs in:

- **Open-source projects** (GitHub, GitLab, Codeberg, etc.): scan code and dependencies, then open well-formed issues or private security advisories.
- **Installed software** (packages, binaries, containers): match versions against known vulnerability databases and file reports with vendors.
- **Websites and web apps**: non-intrusive checks, run **only against targets you own or are explicitly authorized to test**.

> BugRaiser does not exploit anything. It detects, verifies, deduplicates, and drafts reports. A human reviews every report before it is sent.

---

## Why this exists

Finding a bug is easy. Reporting it well is hard: you need to check for duplicates, find the right contact, avoid leaking the issue publicly, and write a clear, reproducible report. BugRaiser automates the tedious parts and keeps a human in control.

## Core features

| Area | What it does |
|---|---|
| Scanners | Lockfile and SBOM dependency audit against OSV (Cargo, npm, pnpm, pip, Poetry, Pipenv, uv, Go, Bundler, Composer), committed-secret patterns, Semgrep/Trivy/gitleaks wrappers, TLS and passive website checks (plus an opt-in active probe), installed pip/npm/cargo and Linux system packages |
| Verification | Confidence scores, re-running the original check (`findings verify`), filtering with `--min-confidence` |
| Deduplication | Fingerprints skip repeated findings; alias grouping (CVE/GHSA); searches the target repository's advisories and issues |
| Severity and intelligence | CVSS 3.x/4.0 scoring, OSV advisory lookup with EPSS and CISA KEV context |
| Report builder | Markdown drafts from templates; sending requires a completed draft and `--confirm` |
| Disclosure router | Finds `SECURITY.md`, `security.txt`, GitHub Private Vulnerability Reporting, and GitLab contacts, also starting from a package name (crates.io, npm, PyPI, RubyGems, Packagist, Go); submits to GitHub, GitLab, Codeberg, Bugzilla, or Jira, writes an unsent email, and drafts public advisories after disclosure |
| Terminal home screen | `bugraiser` with no command opens an interactive screen: your database and what needs review, and a prompt where any command can be typed |
| Human review gate | `bugraiser review` steps through findings and records each decision only after confirmation; nothing is submitted without an approved finding and explicit confirmation |
| Audit log | Hash-chained, actor-attributed record of creation, review, scans (with authorization reference), drafts, and submissions; anchor checks detect a rewritten chain |
| Access and safety | API users with viewer/reviewer roles and rate limits, evidence encryption, `init` responsible-use acceptance, and a `stop` kill switch |

Planned: a plugin SDK, HackerOne and Bugcrowd drafts, and a documentation site. See [ROADMAP.md](ROADMAP.md).

## Install

**From source**, for the newest features (needs Rust 1.89 or later):

```sh
cargo install --git https://github.com/mohi2006august/Vulnerabilities-issuer --locked
```

From a clone, `cargo install --path . --locked` does the same. Either way, `bugraiser` lands in `~/.cargo/bin`, which rustup puts on your `PATH`.

**Release archives:** download an archive for your platform from [GitHub Releases](https://github.com/mohi2006august/Vulnerabilities-issuer/releases): Linux (x86-64, ARM64), macOS (Apple silicon, Intel), and Windows (x86-64). Each release lists SHA-256 checksums in `SHA256SUMS`, and every archive carries a signed build-provenance attestation:

```sh
sha256sum -c SHA256SUMS --ignore-missing
gh attestation verify bugraiser-x86_64-unknown-linux-gnu.tar.gz --repo mohi2006august/Vulnerabilities-issuer
```

Or run the container image (Linux x86-64), which stores findings in a `/data` volume and runs as an unprivileged user:

```sh
docker run --rm -v "$PWD:/work:ro" -v bugraiser-data:/data ghcr.io/mohi2006august/bugraiser scan repo /work --offline
```

[docs/GETTING_STARTED.md](docs/GETTING_STARTED.md) walks through a first scan.

## Set up your database

BugRaiser keeps findings, their review history, and evidence in one SQLite file. Point every terminal at the same file with `~/.config/bugraiser/config.toml` (on Windows, `C:\Users\<you>\.config\bugraiser\config.toml`):

```toml
version = 1

[storage]
path = "~/bugraiser.db"
```

- **Keep it private.** The file holds unreported vulnerabilities, so keep it out of synced folders (OneDrive, Dropbox, iCloud Drive) and out of repositories.
- **Without this file**, BugRaiser uses `bugraiser.db` in the current folder. `BUGRAISER_DATABASE` overrides the path for one terminal.
- **Encrypt evidence** by setting `BUGRAISER_EVIDENCE_KEY` (64 hex characters) before storing evidence from real targets.
- **Website scans** also need the responsible-use rules accepted: run `bugraiser init --accept-responsible-use` before creating the file above, or add `responsible_use_accepted = YYYY-MM-DD` under `[safety]` in it.

[docs/DATABASE.md](docs/DATABASE.md) describes the tables, the finding lifecycle, and the integrity rules.

## GitHub Action

Scan a repository in CI and upload the results to code scanning. Every finding still needs human review; the action never reports anything to third parties.

```yaml
permissions:
  contents: read
  security-events: write
steps:
  - uses: actions/checkout@v4
  - id: bugraiser
    uses: mohi2006august/Vulnerabilities-issuer@v0.2.0
    with:
      offline: "false"          # "true" keeps package names on the runner
      fail-on-findings: "false"
  - uses: github/codeql-action/upload-sarif@v3
    with:
      sarif_file: ${{ steps.bugraiser.outputs.sarif-file }}
```

Inputs: `path`, `version` (a release tag or `latest`), `offline`, `min-confidence`, `sarif-file`, `fail-on-findings`. Outputs: `sarif-file` and `findings` (the count). The action downloads the release for the runner's platform and checks its SHA-256 checksum before running it.

## Quick start

Run `bugraiser` with no command to open the home screen. It shows your database and how many findings need review, and gives you a prompt where any command can be typed, with or without a leading `/`: `/scan repo .`, `/review`, `/findings list`, `/help`, `/quit`.

Or run the commands directly:

```sh
bugraiser scan repo .                         # dependencies (OSV) and committed secrets
bugraiser review                              # decide each finding, one at a time
bugraiser findings list                       # IDs, status, and severity
bugraiser disclosure route FINDING_ID --package npm:left-pad      # where to report
bugraiser findings report FINDING_ID security --output report.md  # draft, then fill it in
bugraiser disclosure raise FINDING_ID --channel email --report report.md   # dry run
bugraiser scan site https://example.com --authorization authorization.toml # only with written permission
```

- **Lockfiles read:** `Cargo.lock`, `package-lock.json`, `pnpm-lock.yaml`, `requirements.txt`, `poetry.lock`, `Pipfile.lock`, `uv.lock`, `go.mod`, `Gemfile.lock`, and `composer.lock`.
- **Privacy:** `--offline` keeps package names on your machine. External scanners run with `--tool semgrep`, `--tool trivy`, or `--tool gitleaks` when they are installed.
- **Review:** every scan result, import, and manual finding starts as `needs-review`, and a finding is reviewed once. `findings review FINDING_ID approved` records a decision without prompts, for scripts.
- **Finding IDs:** the first few characters are enough, as with git commits: `findings list` shows 8, and any start of at least 4 that matches one finding works in every command.
- **Sending:** reports go out only for approved findings, only from a completed draft, and only with `--confirm`. Website scans send nothing outside a valid authorization file.
- **Published advisories:** for dependency findings that are published advisories, upgrade the package; `disclosure route` reminds you not to report them again.

From a source checkout, use `cargo run --` in place of `bugraiser`. See [docs/GETTING_STARTED.md](docs/GETTING_STARTED.md) for the full workflow and [docs/IMPORT_EXPORT.md](docs/IMPORT_EXPORT.md) for JSON and SARIF interchange.

## Documentation

| Doc | Purpose |
|---|---|
| [docs/RESPONSIBLE_USE.md](docs/RESPONSIBLE_USE.md) | **Read first.** Rules, scope, authorization |
| [docs/DISCLOSURE_POLICY.md](docs/DISCLOSURE_POLICY.md) | How reports are timed and routed |
| [docs/GETTING_STARTED.md](docs/GETTING_STARTED.md) | Install and first scan |
| [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) | System design (Rust workspace) |
| [docs/PLUGIN_GUIDE.md](docs/PLUGIN_GUIDE.md) | Writing scanner plugins |
| [docs/THREAT_MODEL.md](docs/THREAT_MODEL.md) | Risks and mitigations |
| [docs/PRIVACY.md](docs/PRIVACY.md) | What data is stored and sent |
| [docs/REPORT_TEMPLATE.md](docs/REPORT_TEMPLATE.md) | Vulnerability and bug report templates |
| [docs/COMMANDS.md](docs/COMMANDS.md) | Every command and its options |
| [docs/CONFIGURATION.md](docs/CONFIGURATION.md) | Supported TOML settings, environment variables, and tokens |
| [docs/IMPORT_EXPORT.md](docs/IMPORT_EXPORT.md) | JSON and SARIF findings interchange |
| [docs/DATABASE.md](docs/DATABASE.md) | Where the database lives, its tables, the finding lifecycle, and integrity rules |
| [templates/](templates/) | Built-in private security and public bug report drafts |
| [docs/FAQ.md](docs/FAQ.md) | Common questions |
| [CONTRIBUTING.md](CONTRIBUTING.md) | How to contribute |
| [AGENTS.md](AGENTS.md) | Minimal-code rules for contributors and AI assistants |
| [GOVERNANCE.md](GOVERNANCE.md) | Roles and decision making |
| [CHANGELOG.md](CHANGELOG.md) | Release history |
| [SECURITY.md](SECURITY.md) | Reporting vulnerabilities in BugRaiser itself |
| [ROADMAP.md](ROADMAP.md) | Milestones |
| [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) | Community standards |

## Local API

`bugraiser serve` starts a loopback-only API on the same database, for tools and dashboards. Set `BUGRAISER_API_TOKEN` (for example, `openssl rand -hex 32`) first, and add per-person tokens with viewer or reviewer roles using `bugraiser users add`. The API can read and review findings, but scans and submissions stay in the CLI. See [docs/API.md](docs/API.md) for routes.

## Ground rules (summary)

1. Only test what you own or have **written permission** to test.
2. No exploitation beyond the minimum proof needed. No data access, no denial of service.
3. Report privately first. Follow coordinated disclosure.
4. Never spam maintainers: one verified, deduplicated, well-written report beats fifty automated ones.

## License

Dual-licensed under either of

- [Apache License, Version 2.0](LICENSE-APACHE)
- [MIT license](LICENSE-MIT)

at your option. Unless you state otherwise, contributions you submit are dual-licensed the same way, without additional terms.

## Status

Pre-1.0 and under active development, written in Rust. Scanning, review, routing, report drafting, gated submission, the audit log, and the local API all work today; the latest release is listed on [GitHub Releases](https://github.com/mohi2006august/Vulnerabilities-issuer/releases), and [CHANGELOG.md](CHANGELOG.md) shows what changed since. Review every finding before acting on it. Next up: see [ROADMAP.md](ROADMAP.md).
