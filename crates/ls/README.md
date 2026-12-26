# headlock-ls

Language server implementation for the headlock language.

## Features

### Text Document Synchronization

Full sync with UTF-16 position encoding.

### Code Actions

| Action                           | Description                                                                                                                                                                                         |
| -------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `source.updateMetadata.headlock` | Sets the `modified` date to today and leaves the rest of the frontmatter as written. Offered when the document has been edited, the frontmatter is valid TOML, and `modified` is not already today. |

### Diagnostics

| Diagnostic               | Description                                                      |
| ------------------------ | ---------------------------------------------------------------- |
| `missing-frontmatter`    | Document lacks `+++` delimited TOML frontmatter                  |
| `invalid-toml`           | Frontmatter is not valid TOML                                    |
| `missing-field`          | Required field (`id`, `created`, `modified`) is missing          |
| `invalid-id-format`      | `id` is not in YYYY-MM format                                    |
| `invalid-date`           | Date field is invalid or malformed                               |
| `created-after-modified` | `created` date is later than `modified` date                     |
| `invalid-heading-level`  | Entry heading is not h6 (`######`)                               |
| `invalid-heading-format` | h6 heading isn't a date with its weekday, as in `2026-01-14 Wed` |
| `id-filename-mismatch`   | `id` field doesn't match filename (without `.md`)                |

## Configuration

| Variable        | Required | Description                                   |
| --------------- | -------- | --------------------------------------------- |
| `HEADLOCK_HOME` | Yes      | Must be the directory opened as the workspace |

Only single-root workspaces are supported.

## Usage

Via `headlock-cli`:

```bash
hl ls
```

### Editor Configuration

#### Helix

Add to `~/.config/helix/languages.toml`:

```toml
[language-server.headlock]
command = "hl"
args = ["ls"]

[[language]]
name = "markdown"
file-types = [{ glob = "entries/*.md" }]
language-servers = ["headlock"]
code-actions-on-save = ["source.updateMetadata.headlock"]
```

#### Zed

The `headlock-zed` extension provides automatic integration.
