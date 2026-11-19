# Pult

A control panel for Claude Code sessions on macOS.

One window that lists every Claude Code session on the machine, grouped by project, with a
live status for each — working, needs you, done, error, not running — and a real terminal
for the selected one. Sessions live in tmux, so they keep running when the window is
closed, and the same session can be attached from any other terminal.

**Status:** early development. Working so far: the window in its final design, a live
session list, a real terminal for the selected session, opening, resuming and starting
sessions with a guard against a second copy, statuses from Claude Code hooks (needs you,
done, error, what a session is doing), notifications, and `pult list`. Not yet: the rest of
the `pult` CLI, a packaged app.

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
crates/core/        pult-core: all session logic, no Tauri and no UI. Dependencies point one
                    way: launch -> sessions -> hooks, history, processes, tmux -> time, log
  src/time.rs       the one place that parses dates and times
  src/log.rs        log lines with a local timestamp
  src/atomic.rs     writing a file through a temp file and a rename
  src/hooks/        Claude Code hooks
    state/          the status record of a conversation: the hook's input, the short
                    "doing" detail, the reducer, the record files, what the user has seen
    settings/       adding and removing Pult's entries in Claude Code's settings file:
                    the pure edit, rendering and diff, the file change with a backup
  src/history/      Claude Code's session history files
    transcript/     lenient, streaming parser of one history file into metadata
    index/          scan of the projects folder with an on-disk cache (only changed or
                    grown files are read again)
  src/processes/    Claude Code's registry of running processes
    registry/       reading the registry entries (only `<pid>.json` files are ever opened)
    liveness/       is a registered process really alive (pid and start time must match)
  src/tmux/         tmux through argument vectors: session names, the client handle,
                    listing, creating owned sessions, the attach command
  src/sessions/     the session list
    model/          Session, Status, Place and the other values sent to the UI
    resolve/        merging history, registry, tmux and hook records into rows: title,
                    project, describing process, hook status, last activity
    snapshot/       one call that reads every source and returns the list
  src/launch/       the "never a second copy" rule: the pure decision what a click does
                    (attach, elsewhere, start, unknown), argument vectors, finding `claude`,
                    and the launcher that carries a start out behind a re-check
  src/testing/      helpers shared by tests in every crate (`testing` feature): private tmux
                    server, temp folder, fake home, fake process table, stand-in program
crates/core/tests/fixtures/  synthetic sample files shared by tests; statuses.json keeps the
                    Rust and UI status lists in sync
crates/cli/         the `pult` command, a thin layer over pult-core
  src/main.rs       reads the environment, builds the context, exits with the code
  src/cli.rs        the commands and their argument parsing
  src/run.rs        dispatches a parsed command
  src/commands/     one file per command (help, list, hook, hooks)
  src/output.rs     text formatting of a session row
src-tauri/          the desktop app: window, plugins, and commands that call pult-core
  src/main.rs       window bootstrap and the exit handler
  src/app.rs        the shared state built from the environment
  src/commands/     the IPC surface, thin: app, sessions, terminal
  src/sessions/     the live list for the window: the feed (sends only when the list
                    changed), opening through the launcher, and the file watcher
                    (path filter, debounce, watched folders)
  src/terminal/     PTYs: spawn, coalesced output, queued input, resize, close; the table
                    of open terminals; the `tmux attach` command; link checking
  tests/config.rs   guards on tauri.conf.json and the capabilities (CSP, no updater)
src-tauri/icons/    app icons, generated from icon-source.svg with `tauri icon` (macOS sizes kept)
ui/src/App.svelte   the window shell: wires the workspace, the clock and the version into the
                    sidebar, the main pane and the "New session" dialog
ui/src/lib/         UI logic and types, unit-tested; dependencies point one way:
                    components -> sessions/, terminal/ -> backend/, ui/
  backend/          thin wrappers over Rust commands and Tauri plugins (types only from
                    lib): app (version), sessions (`watch_sessions`, `session_open`,
                    `session_new`, `session_seen`), terminal (PTY open/write/resize/close,
                    open a link), folder (the system picker), notify (system notifications)
  sessions/         the session domain; workspace.svelte.ts wires the list, the opener, the
                    "New session" dialog, seen turns and notifications together
    model/          the Session type, status, run state, tags and place notes, lamps,
                    the subagent counter text
    list/           the live list state, selection, grouping, search, the history limit,
                    which finished turn to mark as seen, who newly waits for the user
    open/           opening the selected session, the pane state and its note
    new/            starting a session: folders, launch options split into arguments,
                    warnings, the dialog's form state
  terminal/         xterm.js side: dependencies, mounting and teardown, options and theme
                    from tokens, macOS keys, links, renderer choice, resize debouncing,
                    the connection note, the pool of attached terminals
  ui/               generic view helpers: shortcuts, focus trap, list keys, the clock,
                    relative time, the version label, error text
ui/src/components/  UI views (Svelte components), by feature, each with its test beside it
  sidebar/          Sidebar, SearchField, SessionGroup, SessionRow, NewSessionButton
  pane/             SessionPane (the main column), Header, PaneNote, EmptyState
  terminal/         Terminal (one xterm.js on a tmux client), TerminalPool
  dialogs/          NewSessionDialog and its parts: FolderList, LaunchOptions, StartNotes,
                    DialogActions
  shared/           pieces used across features: Modal, Lamp, SessionTags, Kbd
ui/src/styles/      global CSS: tokens.css (all design tokens), fonts.css, base.css (resets and
                    utility classes), controls.css (field label and dialog buttons)
ui/src/testing/     helpers shared by UI tests (synthetic sessions, fake session watch, fake
                    xterm.js and terminal backend)
ui/public/fonts/    bundled Onest and JetBrains Mono (OFL), with sources and checksums
scripts/            check.sh (all checks) and coverage.sh (Rust coverage)
```

Rule: session logic (what sessions exist, their status, whether one may be started) lives
only in `crates/core`. The app and the CLI call it and never re-implement it.

Conventions: one responsibility per module and short files; Rust modules are `name.rs`
plus a `name/` folder (no `mod.rs`), with their tests in `name/tests.rs` or `name/tests/`;
UI tests are `*.test.ts` beside the module. Everything except the window bootstrap is
covered by tests, and `scripts/check.sh` runs them all.

## Hooks

Without hooks Pult knows only "working" and "idle". The exact statuses come from Claude
Code hooks: a small handler, `pult hook`, is registered for twelve hook events and keeps
one short record per conversation in `~/.pult/state/`. It stores the event, the status, the
tool name and a short detail (the start of a command, a file path) — never prompts,
messages, file contents or tool results. It prints nothing, starts no process, uses no
network and always exits 0; every entry except `SessionStart` runs asynchronously, so it
cannot slow a session down.

```
pult hooks status            are the hooks installed
pult hooks install           show the exact change to ~/.claude/settings.json, write nothing
pult hooks install --yes     copy the handler to ~/.pult/bin/pult, back the settings file
                             up beside it, add the entries
pult hooks uninstall [--yes] the same for removing them
```

Existing hooks and every other setting are left as they are; Pult's entries are recognised
by their command string.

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
