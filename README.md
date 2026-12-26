# headlock

A Markdown dialect for journaling, and its tooling.

Headlock organizes a journal into one file per calendar month. Each file opens
with a TOML frontmatter block and separates days with h6 headings, so a whole
month reads as plain CommonMark while staying machine-checkable.

```markdown
+++
id = "2026-01"
created = 2026-01-01
modified = 2026-01-15
+++

###### 2026-01-14 Wed

こんにちは．

###### 2026-01-15 Thu

<!-- -->
```

See [`docs/headlock-spec.md`](docs/headlock-spec.md) for the full language
specification.

## Packages

| Package                          | Description                                                   |
| -------------------------------- | ------------------------------------------------------------- |
| [headlock-cli](crates/cli)       | Command-line interface (open, new, stats, notify, backup, ls) |
| [headlock-ls](crates/ls)         | Language server (sync, code actions, diagnostics)             |
| [headlock-lint](crates/lint)     | Rules for month files                                         |
| [headlock-syntax](crates/syntax) | Parser and writer for month files                             |
| [headlock-zed](crates/zed)       | Zed editor extension                                          |
| [xtask](crates/xtask)            | Developer tasks (fixture generation)                          |

## Backup

[restic](https://restic.net) keeps encrypted snapshots of `HEADLOCK_HOME` in
Cloudflare R2, uncommitted changes included. [secretspec](https://secretspec.dev)
supplies the credentials declared in `secretspec.toml`. Install both globally.

Set up the repository once, from this directory. Store `RESTIC_PASSWORD`
somewhere other than this machine too: without it the backups cannot be read.
`RESTIC_REPOSITORY` has the form
`s3:https://<account id>.r2.cloudflarestorage.com/<bucket>/restic`.

```bash
secretspec check                  # Prompt for the secrets that are not set
secretspec run -- restic init
```

Then back up from any directory:

```bash
hl backup                         # Take a snapshot, delete old ones and verify the repository
```

Each run keeps the last 7 daily, 5 weekly and 12 monthly snapshots and deletes
the rest.

Inspect or restore the snapshots from this directory:

```bash
secretspec run -- restic snapshots
secretspec run -- restic restore latest --target <dir>
```

## License

[MIT](LICENSE)
