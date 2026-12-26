# headlock-cli

Command-line interface for the headlock language tooling ecosystem.

## Installation

```bash
cargo install --path crates/cli
```

## Commands

`open`, `new`, and `stats` share an optional `when` argument that selects the
target month or day. It has four forms:

| Form         | Meaning                                                       |
| ------------ | ------------------------------------------------------------- |
| _(omitted)_  | Today / the current month                                     |
| `N`          | N months back — a bare number is always an offset, not a year |
| `YYYY-MM`    | A specific month                                              |
| `YYYY-MM-DD` | A specific date                                               |

### `hl open [when]`

Open a headlock entry file in Helix editor.

```bash
hl open              # Current month, jump to today's heading
hl open 12           # 12 months back, jump to the 1st
hl open 2025-01      # Specific month, jump to the 1st
hl open 2025-01-15   # Specific date, jump to that heading
```

### `hl new [when]`

Create a new monthly entry file. Idempotent — skips if the entry already
exists. A date (`YYYY-MM-DD`) is rejected.

```bash
hl new              # Current month
hl new 12           # 12 months back
hl new 2025-01      # Specific month
```

### `hl stats [when]`

Show a contribution calendar for the past 365 days of journal writing activity.

```bash
hl stats             # Past year up to today
hl stats 1           # Past year up to the end of last month
hl stats 2025-01     # Past year up to 2025-01-31
hl stats 2025-01-15  # Past year up to 2025-01-15
```

Activity is scaled relative to the busiest day: its character count fills the
cell, and the range up to it is split into four equal bands.

### `hl get`

Download the git bundle from R2 and fetch into the local repository.

### `hl put`

Upload the git bundle to R2.

### `hl notify`

Display a macOS notification. Clicking "Open" opens today's entry in Helix.

### `hl backup`

Take a restic snapshot of `HEADLOCK_HOME`, uncommitted changes included, then
read back the whole repository to verify it. Works from any directory. Needs
`restic` and `secretspec` on `PATH`; see [Backup](../../README.md#backup) for the
one-time setup.

### `hl ls`

Start the headlock language server.

## Configuration

| Variable                            | Required     | Description                                                          |
| ----------------------------------- | ------------ | -------------------------------------------------------------------- |
| `HEADLOCK_HOME`                     | Yes          | Path to the headlock directory                                       |
| `HEADLOCK_CLI_CF_ACCOUNT_ID`        | `get`, `put` | Cloudflare account ID                                                |
| `HEADLOCK_CLI_R2_BUCKET`            | `get`, `put` | Cloudflare R2 bucket name                                            |
| `HEADLOCK_CLI_R2_ACCESS_KEY_ID`     | `get`, `put` | R2 API token access key                                              |
| `HEADLOCK_CLI_R2_SECRET_ACCESS_KEY` | `get`, `put` | R2 API token secret key                                              |
| `HEADLOCK_CLI_ENCRYPTION_KEY`       | `get`, `put` | AES-256-GCM key for R2 bundle (64 hex chars; `openssl rand -hex 32`) |

Entry file location: `${HEADLOCK_HOME}/entries/${YYYY-MM}.md`
