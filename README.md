# Pult

A control panel for Claude Code sessions on macOS.

One window that lists every Claude Code session on the machine, grouped by project, with a
live status for each — working, needs you, done, error, not running — and a real terminal
for the selected one. Sessions live in tmux, so they keep running when the window is
closed, and the same session can be attached from any other terminal.

**Status:** early development: the window shell in its final design with placeholder
sessions, and a real terminal attached to one development tmux session (`pult-dev`); no
real session data yet.

## Principles

- Claude Code is used only as the unmodified `claude` binary inside a terminal. Pult never
  reads credentials or tokens, never calls the Anthropic API and does not use the Agent SDK.
- No network: no telemetry, no auto-updates, no remote fonts or scripts.
- Never a second process for a session that is already running.
- Sessions that Pult did not start can be viewed and attached, never managed.

## Stack

Tauri 2, Rust, Svelte 5, xterm.js, tmux.

## Architecture

```
crates/core/        pult-core: all session logic
  src/model.rs      Session status model
  src/tmux.rs       tmux through argument vectors: name checks, list/has/create owned
                    sessions, the attach command; a handle can target a private server
  src/dev.rs        the development session the terminal shows until real sessions arrive
  src/log.rs        log lines with a local timestamp
  src/testing.rs    test helper: a private tmux server per test (`testing` feature)
crates/core/tests/fixtures/  sample files shared by tests; statuses.json keeps the Rust and UI
                    status lists in sync
crates/cli/         the `pult` command, a thin layer over pult-core
src-tauri/          the desktop app: window, plugins, invoke commands that call pult-core
  src/commands.rs   invoke handlers (thin): terminal open/write/resize/close, open a link
  src/pty.rs        PTY lifecycle: spawn, coalesced output, queued input, resize, close
  src/terminals.rs  the open PTYs of the window, by id
  src/attach.rs     what the terminal attaches to and the attach client's environment
  src/links.rs      http(s) link check and `open` with an argument vector
  src/*_tests.rs    config guards, IPC round trips, PTY + private tmux server tests
src-tauri/icons/    app icons, generated from icon-source.svg with `tauri icon` (macOS sizes kept)
ui/src/lib/         UI logic and types, pure and unit-tested: calls into Rust (api.ts), status
                    and lamp mapping, grouping, search, time formatting, the folder picker,
                    the dialog focus trap and list keys
ui/src/lib/sessions/  the session list: the Session type and its tags and notes, the
                    `watch_sessions` subscription, the live list state, selection and the
                    history limit; opening the selected session (`session_open`) and the
                    pane state; starting a new one (`session_new`): recent folders, launch
                    options split into arguments, warnings
ui/src/lib/terminal/  terminal logic: backend calls and output channel, xterm.js options
                    and theme from tokens, macOS keys, links, renderer choice, resize
                    debouncing, mounting and teardown, the pool of attached terminals
ui/src/components/  UI views (Svelte components): Sidebar, SessionGroup, SessionRow,
                    SessionTags, Lamp, SearchField, NewSession, Main, Header, Terminal,
                    TerminalPlaceholder, EmptyState, NewSessionDialog
ui/src/styles/      global CSS: tokens.css (all design tokens), fonts.css, base.css
ui/src/testing/     helpers shared by UI tests (synthetic sessions, fake session watch, fake
                    xterm.js and terminal backend)
ui/public/fonts/    bundled Onest and JetBrains Mono (OFL), with sources and checksums
scripts/            check.sh (all checks) and coverage.sh (Rust coverage)
```

Rule: session logic (what sessions exist, their status, whether one may be started) lives
only in `crates/core`. The app and the CLI call it and never re-implement it. Tests sit
next to the code they cover (`#[cfg(test)]` modules, `*.test.ts` files).

## Terminal

The main pane runs `tmux attach` in a PTY and shows it with xterm.js (WebGL renderer, DOM
renderer as the fallback). Output reaches the window as raw bytes over a Tauri channel.
Closing the window or the app only detaches the tmux client; the session keeps running.

- Keys: Shift+Enter sends a new line to Claude Code (ESC + CR); Option works as Meta, so
  Option combinations reach Claude Code and tmux (and Option no longer types special
  characters in the terminal); ⌘← / ⌘→ / ⌘⌫ go to line start / end and delete to line
  start; other ⌘ keys belong to the app and the menu.
- Mouse: tmux has the mouse. A plain drag selects in tmux (or in Claude Code) as in any
  terminal; Option-drag selects in xterm.js instead, and ⌘C copies that selection. ⌘V
  pastes as bracketed paste.
- Links open in the default browser on ⌘-click, `http` and `https` only.
- Pult sets `status off` and `window-size latest` on the sessions it owns and never edits
  `~/.tmux.conf`.

## Development

Prerequisites: macOS, tmux, Xcode Command Line Tools, Rust via rustup (the toolchain is pinned in
`rust-toolchain.toml`), Node.js with npm, and for coverage
`cargo install --locked cargo-llvm-cov@0.9.1`.

```sh
npm ci                     # install UI dependencies (install scripts are disabled in .npmrc)
npm run tauri dev          # run the app with the Vite dev server on port 1420
npm run build              # build the UI into dist/
npx vite preview           # serve dist/ on port 1421 with the app's production CSP
cargo build -p pult-app    # build the app binary
scripts/check.sh           # format, clippy, Rust tests, svelte-check, UI tests with coverage
                           # (the tmux tests need tmux and use private servers only)
scripts/coverage.sh        # Rust line coverage with a minimum threshold
```

## Licence

MIT — see `LICENSE`.
