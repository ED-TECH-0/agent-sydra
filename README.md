# Sydra

Local-first AI agent workspace written in Rust: a coding harness, a self‑improvement
loop, and a desktop UI in one binary set. Everything runs on your machine; the only
network traffic is to the model backend you choose.

## Requirements

- Rust stable (edition 2024)
- Linux (Wayland/X11) or Windows
- A model backend: any OpenAI-compatible API, Ollama, or Gemini

## Build

```bash
cargo build --release
```

## Run

Desktop UI:

```bash
cargo run -p sydra-ui --release
# or: ./target/release/sydra-ui
```

CLI:

```bash
./target/release/sydra --help
./target/release/sydra init .
./target/release/sydra serve --bind 127.0.0.1:3000
./target/release/sydra run "explain this repo" --mode code
```

The server exposes:

- `GET /health` → `ok`
- `GET /sessions` → session list
- `GET /events` → WebSocket event stream

## Modes

| Mode | Purpose |
|------|---------|
| `code` | Normal coding agent: read, write, edit, bash, grep, glob, web, LSP, tree-sitter |
| `self-evolve` | Improves its own skills with a checkpoint/rollback ledger |
| `instinct` | User-enabled only, time-boxed, budgeted, kill-switch controlled |

The safety floor is always on: sandboxed to the working directory, core changes need
human approval with a diff, secrets live in the OS keychain, and every action is logged.

## Workspace layout

```
sydra-core      modes, permissions, checkpoints, budgets
sydra-tools     read/write/edit/bash/grep/glob/webfetch/lsp/treesitter/patch + fast
sydra-sandbox   per-OS process sandbox (landlock/seccomp, job objects, sandbox-exec)
sydra-models    OpenAI-compatible, Ollama, Gemini providers
sydra-memory    SQLite + FTS5 memory store
sydra-skills    skill loader, ledger, rollback
sydra-agents    subagent pool
sydra-server    Axum HTTP + WebSocket API
sydra-i18n      Fluent-based strings
sydra-ui        Slint desktop UI
sydra-cli       `sydra` command line
```

## Status

The workspace compiles, the CLI and server run, and the desktop UI opens natively.
The agent loop itself is still a skeleton (Milestone 1): `sydra run` echoes the prompt
and the UI echoes messages rather than calling a model yet.

## License

MIT OR Apache-2.0
