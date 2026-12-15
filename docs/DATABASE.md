# Database design

BugRaiser keeps everything it knows in one local SQLite file: findings, their review
and disclosure history, evidence, and API users. The CLI, the interactive home screen,
and the local API all read and write the same file. Nothing in it is uploaded
anywhere by BugRaiser.

## Where it lives

BugRaiser picks the file in this order:

1. `BUGRAISER_DATABASE`, for one terminal or one command.
2. `storage.path` in the configuration file (`~/.config/bugraiser/config.toml`, or
   `./bugraiser.toml` for a project).
3. `./bugraiser.db` in the current folder.

Use one database per person at a fixed path, so every terminal sees the same
findings:

```toml
# ~/.config/bugraiser/config.toml
version = 1

[storage]
path = "~/bugraiser.db"
```

The file holds unreported vulnerabilities. Keep it:

- **Out of synced folders** such as OneDrive, Dropbox, or iCloud Drive, which copy it
  to the cloud. On Windows, `C:\Users\<you>\bugraiser.db` is outside OneDrive;
  `C:\Users\<you>\OneDrive\...` is not.
- **Out of repositories.** Never commit it; the fallback `./bugraiser.db` lands in
  whatever folder you run BugRaiser from, which is why a fixed `storage.path` is
  recommended.
- **Private to you.** On Linux and macOS BugRaiser sets the file to `0600`. On
  Windows it inherits the folder's permissions, and your user folder is private to
  your account by default.

Set `BUGRAISER_EVIDENCE_KEY` (64 hex characters) before storing evidence from real
targets, so evidence is encrypted with AES-256-GCM. Keep the key in a password
manager: evidence stored with it cannot be read without it.

## Data model

```mermaid
erDiagram
    findings ||--o{ audit_log : "history of"
    findings ||--o{ evidence : "supported by"
    api_users ||..o{ audit_log : "acts as (actor)"

    findings {
        TEXT id PK
        TEXT title
        TEXT target
        TEXT scanner
        TEXT component
        TEXT severity
        TEXT status
        INTEGER created_at
        TEXT kind
        TEXT details
        TEXT refs
        TEXT cvss_vector
        REAL cvss_score
        REAL confidence
        TEXT fingerprint UK
    }
    audit_log {
        INTEGER id PK
        TEXT finding_id FK
        TEXT action
        INTEGER created_at
        TEXT detail
        TEXT hash
        TEXT actor
    }
    evidence {
        TEXT id PK
        TEXT finding_id FK
        TEXT contents
        INTEGER created_at
    }
    api_users {
        TEXT name PK
        TEXT role
        TEXT token_hash UK
        INTEGER created_at
        INTEGER revoked_at
    }
```

### `findings`

One row per issue, whatever found it.

| Column | Type | Rules | Purpose |
|---|---|---|---|
| `id` | TEXT | Primary key, UUID v4 | What every command takes as `FINDING_ID` |
| `title` | TEXT | Required, at most 2,000 characters, redacted | One-line summary |
| `target` | TEXT | Required, at most 2,000 characters, redacted | File, URL, or system the finding is about |
| `scanner` | TEXT | Required, redacted | What found it: `osv`, `bugraiser-secrets`, `bugraiser-web`, `trivy`, `gitleaks`, a SARIF tool such as Semgrep, a plugin, or `manual` |
| `component` | TEXT | Optional, redacted | Package (`npm:lodash@4.17.15`), rule and location, or check |
| `severity` | TEXT | Optional, redacted | Usually `critical`, `high`, `medium`, or `low`; filled in from the CVSS score when only a vector is given |
| `status` | TEXT | Required, indexed | Lifecycle stage; see below |
| `created_at` | INTEGER | Unix seconds | When it was stored |
| `kind` | TEXT | `vulnerability` (default), `hardening`, or `bug` | Only `bug` may go to a public issue tracker |
| `details` | TEXT | Optional, at most 16,000 characters, redacted | Description, fix, advisory link |
| `refs` | TEXT | JSON array, at most 50 | CVE, GHSA, CWE, and URL references |
| `cvss_vector` | TEXT | Optional, validated | CVSS 3.x or 4.0 vector |
| `cvss_score` | REAL | Computed from the vector | Base score |
| `confidence` | REAL | 0 to 1 | Lowered for test paths, raised by `findings verify` |
| `fingerprint` | TEXT | Unique | Hash of what makes two findings the same; repeated scans are skipped |

### `audit_log`

An append-only, hash-chained history. Every creation, review decision, verification,
draft, routing, evidence change, and submission adds a row.

| Column | Type | Purpose |
|---|---|---|
| `id` | INTEGER | Order of the chain |
| `finding_id` | TEXT | The finding it concerns (indexed) |
| `action` | TEXT | `created`, a status such as `approved`, or an event such as `report-drafted` |
| `created_at` | INTEGER | Unix seconds |
| `detail` | TEXT | Redacted context, such as a report path or channel |
| `hash` | TEXT | SHA-256 of the previous hash and this entry |
| `actor` | TEXT | `cli:<user>` or the API user who acted |

`bugraiser audit verify` recomputes the chain. Record `bugraiser audit head` somewhere
outside the database now and then; `audit verify --expected <head>` then also
detects a chain that was rewritten from the start.

### `evidence`

Text that supports a finding, such as a redacted request and response. At most
256 KiB per item and 2 MiB per finding. Encrypted when `BUGRAISER_EVIDENCE_KEY` is
set. `evidence purge` and `evidence expire --older-than-days` delete it, and
`secure_delete` overwrites the deleted pages.

### `api_users`

Users of the local API with a `viewer` or `reviewer` role. Only a SHA-256 hash of
each token is stored; the token is shown once, when the user is added.

## Finding lifecycle

```mermaid
stateDiagram-v2
    [*] --> needs_review: scan, import, or findings add
    needs_review --> approved: review a
    needs_review --> rejected: review r
    needs_review --> duplicate: review d
    needs_review --> false_positive: review f
    approved --> submitted: disclosure raise --confirm, or findings mark submitted
    submitted --> acknowledged
    submitted --> fixed
    acknowledged --> fixed
    submitted --> disclosed
    acknowledged --> disclosed
    fixed --> disclosed
```

A finding is reviewed once: the status check and update happen in one `BEGIN
IMMEDIATE` transaction, so two reviewers cannot both decide it. Nothing is ever
submitted from any state other than `approved`.

## Display tokens

How the terminal UI (home screen, `review`, `findings list`) shows stored values, so
every screen reads the same way.

| Token | Values | Style |
|---|---|---|
| Status: waiting | `needs-review` | Amber |
| Status: moving forward | `approved`, `submitted`, `acknowledged`, `fixed`, `disclosed` | Green |
| Status: closed | `rejected`, `duplicate`, `false-positive` | Dim |
| Severity: urgent | `critical`, `high` | Bold red |
| Severity: moderate | `medium` | Amber |
| Severity: minor | `low`, `info`, none | Dim |
| Confidence | 0 to 1 | Two decimals; `-` when unknown |
| Long text | Titles over 48 columns, targets over 36 | Shortened with `…` in tables; shown in full by `findings show` and `review` |
| Untrusted text | Everything that came from a target | Control and invisible formatting characters escaped |

## Integrity rules

- **Deduplication:** the unique `fingerprint` index makes re-scans and re-imports
  skip findings that are already stored.
- **Redaction first:** every text field of a finding, evidence, and audit details
  pass through secret redaction before they are written.
- **Nothing is deleted from the history:** findings and audit entries are never
  deleted; only evidence can be purged.
- **Bounded input:** imports take at most 5,000 findings and 8 MiB, and exports at
  most 50,000 findings.
- **Concurrency:** foreign keys are on, and writers wait up to 5 seconds for each
  other (CLI and API on the same file) instead of failing.

## Schema versions

The schema version is SQLite's `PRAGMA user_version`. Each migration runs in one
`BEGIN IMMEDIATE` transaction when a newer BugRaiser first opens the file.

| Version | Change |
|---|---|
| 0 | `findings`, `audit_log`, `evidence` |
| 1 | Finding kind, details, references, CVSS, confidence, and fingerprint; the hash chain, backfilled for existing entries |
| 2 | `api_users`, and the actor of each audit entry |

New migrations add columns or tables, backfill deterministically, bump
`user_version` in the same transaction, and never rewrite audit entries.
Opening a database with an older BugRaiser than the one that last migrated it is not
supported.

## Reading it directly

The file is ordinary SQLite, so read-only queries work in any SQLite client:

```sql
-- Findings waiting for review, most severe first
SELECT id, severity, title FROM findings
WHERE status = 'needs-review'
ORDER BY CASE severity WHEN 'critical' THEN 0 WHEN 'high' THEN 1
                       WHEN 'medium' THEN 2 ELSE 3 END, created_at DESC;

-- One finding's history
SELECT datetime(created_at, 'unixepoch'), action, actor, detail
FROM audit_log WHERE finding_id = ? ORDER BY id;
```

Make changes through BugRaiser rather than by hand: a manual `UPDATE` skips the audit
chain, and `audit verify` will not show it.

## Known gaps

| Gap | Risk | Planned direction |
|---|---|---|
| No backup command | Copying the file while the API writes can catch it half-written | `bugraiser backup <path>` using `VACUUM INTO`, which takes a consistent snapshot |
| `./bugraiser.db` fallback | Databases scattered across folders, possibly synced or committed | Warn when the database is inside a git work tree or a synced folder |
| Status, severity, and kind are checked in code, not by the schema | A hand-edited row can hold an unknown value | `CHECK` constraints in a future migration (needs a table rebuild) |
| Windows file permissions are inherited | A database placed in a shared folder is readable by others | Document the home-folder location; tighten the ACL if needed |
| Rollback journal, not WAL | The CLI waits while the API writes, and the reverse | WAL mode if concurrent use grows |
