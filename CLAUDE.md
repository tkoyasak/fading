# CLAUDE.md

## Headlock Language

Headlock is a Markdown dialect for journaling. Entries are organized by month in separate files, structured with TOML frontmatter and h6 headings.

```markdown
+++
id = "2026-01"
created = 2026-01-01
modified = 2026-01-15
+++

###### 2026-01-14 Wed

こんにちは．

###### 2026-01-15 Thu

また明日ね．

###### 2026-01-16 Fri

<!-- -->
```

- **Frontmatter**: TOML enclosed in `+++` — `id` (YYYY-MM, matches filename), `created`, `modified` (auto-updated by LS)
- **Entries**: Separated by `###### YYYY-MM-DD Day` headings
- **Empty days**: Use `<!-- -->` as placeholder (preserved by Markdown formatters)

## Repository Structure

Rust workspace (Edition 2024, MSRV 1.100.1).

- `crates/cli`: `headlock-cli` — CLI binary `hl` (open, new, stats, get, put, notify, backup, ls commands)
- `crates/ls`: `headlock-ls` — Language server (sync, code actions, diagnostics)
- `crates/lint`: `headlock-lint` — Rules for month files, free of LSP types
- `crates/syntax`: `headlock-syntax` — Parser and writer for month files
- `crates/zed`: `headlock-zed` — Zed editor extension (cdylib)
- `crates/xtask`: `xtask` — developer tasks (fixture generation)

`fixtures/entries/*.md` are **generated** (git-ignored). In debug builds `headlock-cli`
uses `fixtures` as `HEADLOCK_HOME`. Two steps, both git-ignored:
`cargo xtask corpus` downloads the source corpus into `crates/xtask/corpus/` (needs
`gh`), then `cargo xtask fixtures` regenerates the entries from that cache (offline).
Sources are listed in `crates/xtask/works.txt`.

## Commands

### Tools (`mise`)

Tools are declared in `mise.toml`. There are no commit hooks; run the check by hand before pushing.

```bash
mise install     # Install the declared tools
mise run fmt     # Format Rust, Markdown, TOML, YAML and JSON
mise run check   # Check formatting and scan unpushed commits for secrets
```

### Secrets (`secretspec`)

Environment variables for CLI commands are managed via [secretspec](https://secretspec.dev). Profiles and vars are defined in `secretspec.toml`.

```bash
secretspec run -- cargo run -p headlock-cli -- put
```

The `development` profile covers all `HEADLOCK_CLI_*` vars. `HEADLOCK_HOME` is not included (set separately).

### Rust

Replace `{package}` with a package name from the list above.

```bash
cargo build -p {package}
cargo test -p {package}
cargo clippy -p {package} -- -D warnings
cargo fmt
cargo llvm-cov -p {package}

cargo run -p headlock-cli -- open
cargo run -p headlock-cli -- new
cargo run -p headlock-cli -- new 2026-04
cargo run -p headlock-cli -- stats
cargo run -p headlock-cli -- stats 2026-04
cargo run -p headlock-cli -- stats 1   # 1 month back
cargo run -p headlock-cli -- get
cargo run -p headlock-cli -- put
cargo run -p headlock-cli -- notify
cargo run -p headlock-cli -- ls

env UPDATE_XFLAGS=1 cargo build -p headlock-cli   # Regenerate xflags code

cargo xtask corpus     # Download source corpus into crates/xtask/corpus (needs `gh`)
cargo xtask fixtures   # Regenerate fixtures/entries/*.md from the cached corpus
```

## Key Patterns

### CLI (`headlock-cli`)

- `xflags` macro generates argument parsing in `src/flags.rs`
- Commands implement `Cmd` trait: `run(self) -> anyhow::Result<()>`
- `HEADLOCK_HOME` env var is required for `open`, `new`, `get`, and `put` commands
- `HEADLOCK_CLI_CF_ACCOUNT_ID` env var is required for `get`, `put` (Cloudflare account ID)
- `HEADLOCK_CLI_R2_BUCKET` env var is required for `get`, `put` (R2 bucket name)
- `HEADLOCK_CLI_R2_ACCESS_KEY_ID` env var is required for `get`, `put` (R2 API token access key)
- `HEADLOCK_CLI_R2_SECRET_ACCESS_KEY` env var is required for `get`, `put` (R2 API token secret key)
- `HEADLOCK_CLI_ENCRYPTION_KEY` env var is required for `get` and `put` (64 hex chars = 32-byte AES-256-GCM key; generate with `openssl rand -hex 32`)

### Language Server (`headlock-ls`)

- **Activation**: Only when `HEADLOCK_HOME` is the directory opened as the workspace (single-root only)
- **Diagnostics**: `headlock_lint::lint` returns findings with byte spans; `diagnostics.rs` converts them to LSP
- **Document storage**: `Mutex<HashMap>`; no handler holds the lock across an `await`
- **Sync**: Full text, UTF-16 positions
- **Parsing**: `headlock_syntax::parse` on every request, without a cached tree

## Testing

All tests are inline `#[cfg(test)]` modules (no `tests/` directories).

### Property-Based Testing

Uses `proptest` extensively. Convention: `ProptestConfig::with_cases(1000)`.

- Define reusable strategies in `mod strategies` within test modules
- Prefer generating valid data directly over filtering (e.g., day offsets instead of regex dates)
- Property test names start with `prop_`

### Per-Crate Test Notes

- **headlock-ls backend**: `Editor` in `backend.rs` drives the server with LSP messages (`#[tokio::test]`)
- **headlock-zed**: No tests (thin wrapper around external API)
