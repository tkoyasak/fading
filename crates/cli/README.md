# headlock-cli

Command-line interface for the headlock language tooling ecosystem.

## Installation

```bash
cargo install --path crates/cli
```

## Commands

`open`, `new`, and `stats` share an optional `when` argument that selects the
target month or day. It has four forms:

| Form          | Meaning                                                       |
| ------------- | ------------------------------------------------------------- |
| _(omitted)_   | Today / the current month                                     |
| `N`           | N months back — a bare number is always an offset, not a year |
| `YYYY-MM`     | A specific month                                              |
| `YYYY-MM-DD`  | A specific date                                               |

### `headlock open [when]`

Open a headlock entry file in Helix editor.

```bash
headlock open              # Current month, jump to today's heading
headlock open 12           # 12 months back, jump to the 1st
headlock open 2025-01      # Specific month, jump to the 1st
headlock open 2025-01-15   # Specific date, jump to that heading
```

### `headlock new [when]`

Create a new monthly entry file. Idempotent — skips if the entry already
exists. A date (`YYYY-MM-DD`) is rejected.

```bash
headlock new              # Current month
headlock new 12           # 12 months back
headlock new 2025-01      # Specific month
```

### `headlock stats [when]`

Show a contribution calendar for the past 365 days of journal writing activity.

```bash
headlock stats             # Past year up to today
headlock stats 1           # Past year up to the end of last month
headlock stats 2025-01     # Past year up to 2025-01-31
headlock stats 2025-01-15  # Past year up to 2025-01-15
```

Activity is scaled relative to the busiest day: its character count fills the
cell, and the range up to it is split into four equal bands.

### `headlock get`

Download the git bundle from R2 and fetch into the local repository.

### `headlock put`

Upload the git bundle to R2.

### `headlock notify`

Display a macOS notification. Clicking "Open" opens today's entry in Helix.

### `headlock ls`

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
