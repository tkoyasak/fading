# CLAUDE.md

Headlock is a Markdown dialect for journaling. The format is specified in `docs/headlock-spec.md`.

## Fixtures

`fixtures/entries/*.md` are **generated** (git-ignored). In debug builds `headlock-cli`
uses `fixtures` as `HEADLOCK_HOME`. Two steps, both git-ignored:
`cargo xtask corpus` downloads the source corpus into `crates/xtask/corpus/` (needs
`gh`), then `cargo xtask fixtures` regenerates the entries from that cache (offline).
Sources are listed in `crates/xtask/works.txt`.

## Commands

There are no commit hooks; run the check by hand before pushing.

```bash
mise run fmt     # Format Rust, Markdown, TOML, YAML and JSON
mise run check   # Check formatting and scan unpushed commits for secrets

cargo clippy -p {package} -- -D warnings
cargo llvm-cov -p {package}

env UPDATE_XFLAGS=1 cargo build -p headlock-cli   # Regenerate xflags code
```

The restic credentials come from [secretspec](https://secretspec.dev) (`secretspec run -- restic snapshots`).
`HEADLOCK_HOME` is not included (set separately).

## Key Patterns

- `headlock-lint` stays free of LSP types; `diagnostics.rs` in `headlock-ls` converts its findings
- **Activation**: `headlock-ls` runs only when `HEADLOCK_HOME` is the directory opened as the workspace (single-root only)
- **Document storage**: `Mutex<HashMap>`; no handler holds the lock across an `await`
- **Parsing**: `headlock_syntax::parse` on every request, without a cached tree

## Testing

All tests are inline `#[cfg(test)]` modules (no `tests/` directories).

### Property-Based Testing

Uses `proptest` extensively. Convention: `ProptestConfig::with_cases(1000)`.

- Define reusable strategies in `mod strategies` within test modules
- Prefer generating valid data directly over filtering (e.g., day offsets instead of regex dates)
- Property test names start with `prop_`
