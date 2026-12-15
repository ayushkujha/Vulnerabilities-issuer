# Changelog

All notable changes are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project adheres to
[Semantic Versioning](https://semver.org/). Before 1.0, minor versions may contain breaking changes.

## [Unreleased]

### Added
- `scan repo` reads `uv.lock` (PyPI packages from a package index; editable, path, git, and URL sources are skipped) and `pnpm-lock.yaml` (lockfile versions 5, 6, and 9; local, linked, git, and tarball sources are skipped).
- `disclosure route --package ECOSYSTEM:NAME` finds the reporting channels for a package by taking its GitHub or GitLab repository from its registry (crates.io, npm, PyPI, RubyGems, Packagist) or Go module path. Only a validated github.com or gitlab.com repository path is taken from registry data, no other URL from it is fetched, and the reviewer is reminded to confirm the repository belongs to the package.
- `bugraiser` with no command opens an interactive home screen in a terminal: a banner, the database and how many findings need review, responsible-use and GitHub-token status, the current folder and branch, and a prompt where any command can be typed (`/scan repo .`, `/review`, `/help`, `/quit`). Each line runs exactly as on the command line. Outside a terminal it prints help, as before. Colours honour `NO_COLOR`; no new crates.
- Short finding IDs: every command that names a finding accepts the first characters of its ID (at least 4, and enough to match one finding only; an ambiguous start is refused rather than guessed). The local API still takes full IDs.
- `findings list` in a terminal shows a bordered table: 8-character IDs, aligned columns, coloured status and severity, and titles and targets sized to the terminal's width (shortened with … when needed, so rows fit 80 columns). Piped or redirected output keeps full IDs and the `|`-separated lines.

### Changed
- Terminal output escapes only control characters and invisible or direction-changing Unicode formatting (such as U+202E and zero-width spaces), so text cannot drive the terminal or disguise itself. Quotes, backslashes, and non-ASCII letters now print as they are instead of as escapes such as `\'` and `\u{e9}`.

## [0.2.0] - 2026-12-13

### Added
- `bugraiser review`: steps through the findings that need review one at a time, showing every field with target-supplied text escaped, and records approve, reject, duplicate, or false-positive only after a `y` confirmation. Decisions are audited like `findings review`. No new dependencies.
- CI runs `scan repo` with the Semgrep, Trivy, and gitleaks wrappers against pinned, checksum-verified releases of the real tools and checks that each tool's findings are stored and the planted secrets are not.

### Fixed
- `scan repo --semgrep-config` with a relative path to local rules failed, because Semgrep runs from a temporary directory; the path is now made absolute first.

## [0.1.1] - 2026-12-13

### Added
- CI tests the GitHub Action against the published release on Linux (x86-64, ARM64), macOS (Apple silicon), and Windows: an online scan of the fixture, and an offline scan of a planted key with `fail-on-findings` that checks the key is reported and redacted.

### Fixed
- The GitHub Action failed on Windows runners, whose Git Bash has no `unzip`; it now unpacks the Windows release with PowerShell.

## [0.1.0] - 2026-12-13

### Added
- Initial documentation set: README, responsible use, disclosure policy, architecture,
  report templates, configuration, plugin guide, threat model, privacy, FAQ, governance.
- Dual license: MIT OR Apache-2.0.
- Cargo workspace metadata, pinned Rust toolchain, dependency policy, CI checks, and
  pre-commit hooks.
- TOML configuration loading for the database path and local API port.
- Bounded JSON and SARIF 2.1.0 findings import/export; imported findings always require review.
- Bearer-token authentication for all loopback API routes.
- The `constant_time_eq` dependency is used to compare API bearer tokens without an early-exit string comparison.
- The `chrono` dependency supplies UTC calendar-date checks for expiring authorizations.
- Versioned authorization-file parsing and host include/exclude/date checks; the network scanner gate remains pending.
- A loopback-only intentionally vulnerable Python fixture for future scanner work.
- Local private-security and public-bug report drafts with explicit review placeholders; no submission support.
- Approved-finding handoff to a GitHub private advisory form without embedding report data or submitting it.
- Bounded, redacted text evidence with export, purge, and `evidence expire --older-than-days` retention; deleted content is overwritten (`secure_delete`).
- `scan repo`: OSV.dev lookups for Cargo.lock, package-lock.json, requirements.txt, poetry.lock, Pipfile.lock, go.mod, Gemfile.lock, and composer.lock (aliases merged, withdrawn advisories skipped); a built-in secret scanner; and optional Semgrep, Trivy, and gitleaks wrappers that run with a cleared environment, a timeout, and BugRaiser-owned configuration. Compromised Trivy releases 0.69.4–0.69.6 are refused.
- `scan site`: passive header, cookie, CORS, HTTPS-redirect, security.txt, and exposed-file checks gated by the authorization file on every request, rate limited, and honouring robots.txt.
- `scan host`: installed pip, global npm, and cargo packages checked against OSV.
- `intel lookup` (OSV record, CVSS score, EPSS, CISA KEV) and `intel duplicates`.
- `disclosure route`, `disclosure duplicates`, `disclosure raise` (GitHub private reports, public issues for non-security bugs, unsent email drafts; dry run unless `--confirm`), and `disclosure status` deadlines.
- `findings show`, `findings verify`, and `findings mark` for disclosure progress; `GET /api/v1/findings/{id}`; `--version`.
- Dependencies: `ureq` with `rustls`/`aws-lc-rs` and the OS trust store (HTTP client), `aws-lc-rs` (SHA-256), `cvss` (CVSS 3.x/4.0 scoring), and `thiserror` (crate error type).
- `scan host` covers Debian, Ubuntu, Alpine, AlmaLinux, and Rocky system packages; `scan sbom` (CycloneDX/SPDX JSON) and `sbom export` (CycloneDX 1.5).
- `scan site` checks the TLS certificate first and offers an opt-in `--active` reflection probe gated by `allow_active = true`; website scans require `init --accept-responsible-use`.
- GitLab (confidential and public), Codeberg/Forgejo, Bugzilla, and Jira issue channels (Bugzilla and Jira refuse security findings unless a security group or level is configured), GitLab route discovery, and `disclosure advisory` drafts gated on fix, disclosure, or the 90-day deadline.
- `init`, `stop` (cross-process kill switch; external tools are killed with their process tree), `RUST_LOG` diagnostics via `tracing`.
- API users with viewer/reviewer roles, per-user rate limits, and actor attribution in audit entries; evidence encryption (`BUGRAISER_EVIDENCE_KEY`, AES-256-GCM); `audit head` and `audit verify --expected`.
- Integration tests: the API router is exercised in-process (tokens, roles, 401/403/404/409/413/429, audit attribution) and the CLI binary end to end without network access (review, import/export, offline scans, init and scope gating, the raise gates, stop, SBOM export).
- Release packaging: a tag-triggered workflow builds Linux (x86-64, ARM64), macOS (Apple silicon, Intel), and Windows archives with SHA-256 checksums and signed build-provenance attestations, and publishes a distroless, non-root container image to GHCR. A `Dockerfile` builds the image locally, and `action.yml` provides a GitHub Action that downloads a checksum-verified release, scans a repository, and writes SARIF.
- `scan plugin`: runs external plugins over the stdin/stdout JSON protocol in docs/PLUGIN_GUIDE.md with a cleared environment, private working directory, timeout, and output limits; network and authorization-requiring plugins are refused for now.
- API routes for review workflows: disclosure progress, Markdown report drafts, evidence (reviewers only), disclosure status, duplicate suggestions, audit verification with anchors, and JSON/SARIF import with an 8 MiB limit.
- Fuzzing: cargo-fuzz targets for lockfiles and package lists, tool reports, SBOMs, website responses, text handling, and imports (`fuzz/`), a stable-Rust smoke test that replays seeds and mutations (`tests/fuzz_smoke.rs`), and a CI fuzz job. The crate is now a library plus a thin `bugraiser` binary, so fuzz targets can call the parsers; entry points exist only with the `fuzzing` feature.

### Changed
- Dates use `jiff` instead of `chrono`, which is unmaintained (RUSTSEC-2026-0543); `serde_json` is updated to 1.0.157 (RUSTSEC-2026-0649, -0650, -0659) and yanked `serde` and `pin-project-lite` versions are replaced. `cargo deny` now checks only the platforms BugRaiser ships for, so wasm32-only dependencies are not evaluated.
- Findings gain kind, details, references, CVSS vector and score, confidence, and a fingerprint; existing databases are migrated in place. Findings whose fingerprint is already stored are skipped on scan and import (manual and API additions return 409).
- Audit entries are SHA-256 hash-chained (`audit verify`) and now also record verification, drafts, routing, evidence changes, and submissions.
- Redaction now runs before length validation and also covers quoted JSON keys, passwords in URLs, `AWS_SECRET_ACCESS_KEY`-style names, ASIA keys, npm tokens, Slack webhooks, JWTs, and PEM private keys.
- SARIF import falls back to rule-level severity, skips suppressed and non-failing results, accepts `null` results, and restores every field from BugRaiser's own export.
- The evidence quota counts bytes; the database waits for concurrent writers instead of failing; exports and drafts are created with owner-only permissions on Unix.
- Errors print as plain messages.
- `src/main.rs` is split into `store`, `api`, `cli`, `config`, `authz`, `report`, and `redact` modules with no behavior change.

## Release process

1. Move *Unreleased* entries under a new version heading with the date.
2. Bump the version in `Cargo.toml` and run `cargo update -w`.
3. Tag `vX.Y.Z` (signed) and push. The Release workflow checks that the tag matches `Cargo.toml`, builds archives for Linux, macOS, and Windows, publishes them to a GitHub release with `SHA256SUMS` and build-provenance attestations, and pushes `ghcr.io/<owner>/bugraiser:X.Y.Z`.
4. Replace the generated release notes with this file's section for the version.
5. Publish to crates.io manually with `cargo publish` (not automated yet).
6. Security fixes: release the fix first, then publish the advisory (see `docs/DISCLOSURE_POLICY.md`).

[Unreleased]: https://github.com/mohi2006august/Vulnerabilities-issuer/compare/v0.2.0...HEAD
[0.2.0]: https://github.com/mohi2006august/Vulnerabilities-issuer/compare/v0.1.1...v0.2.0
[0.1.1]: https://github.com/mohi2006august/Vulnerabilities-issuer/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/mohi2006august/Vulnerabilities-issuer/releases/tag/v0.1.0
