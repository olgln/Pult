# Pult

A control panel for Claude Code sessions on macOS.

One window that lists every Claude Code session on the machine, grouped by project, with a
live status for each — working, needs you, done, idle, error, not running — and a real
terminal for the selected one. Sessions live in tmux, so they keep running when the window
is closed, and the same session can be attached from any other terminal.

**Status:** early development. Working so far: the window in its final design, a live
session list, a real terminal for the selected session, opening, resuming and starting
sessions with a guard against a second copy, statuses from Claude Code hooks (needs you,
done, error, what a session is doing), notifications, a warning when a conversation is
started a second time, "Open in VS Code", keyboard shortcuts, renaming and archiving
sessions, removing stopped background sessions, a settings dialog, the `pult` command
(list, attach, new and a picker), and an app bundle built and installed by
`scripts/bundle.sh`.

## Principles

- Claude Code is used only as the unmodified `claude` binary inside a terminal. Pult never
  reads credentials or tokens, never calls the Anthropic API and does not use the Agent SDK.
- No network: no telemetry, no auto-updates, no remote fonts or scripts.
- Never a second process for a session that is already running.
- Sessions that Pult did not start can be viewed and attached; Pult never stops, kills or
  restarts them. The one change it makes is, on request, Claude Code's own `claude rm` on
  a stopped background session (see Remove under Window).

## Stack

Tauri 2, Rust, Svelte 5, xterm.js, tmux.

## Architecture

```
crates/core/        pult-core: all session logic, no Tauri and no UI. Dependencies point one
                    way: launch -> sessions -> hooks, history, processes, jobs, tmux, prefs
                    -> atomic, safe_id, text, time, log, login_env
  src/time.rs       the clock in milliseconds, calendar arithmetic, and the one place that
                    parses dates and times
  src/log.rs        log lines with a local timestamp; the local time zone's offset
  src/atomic.rs     writing a file through a temp file and a rename; reading another
                    program's small file
  src/safe_id.rs    conversation ids safe as a file name or a key
  src/text.rs       collapsing whitespace and cutting text to a length in characters
  src/login_env/    for an app started by launchd: `PATH` and `LANG` read from the login
                    shell (fixed script, time limit) and what to set from them
  src/hooks/        Claude Code hooks
    event.rs        the hook event names Pult knows (`HookEvent`); others are ignored
    second_copy/    the warning on `SessionStart` when the conversation already runs in
                    another live `claude` process (the hook's own one excluded)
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
    ancestry/       a process's parent chain, to tell the hook's own `claude` from others
  src/jobs.rs       Claude Code's registry of background jobs: each job folder's
                    `state.json` (nothing else is opened), its state and one-line summary,
                    one job per conversation
  src/tmux/         tmux through argument vectors: session names, the client handle,
                    listing, creating owned sessions, the attach command
  src/prefs.rs      Pult's own preferences (`prefs.json`): lenient reading, saving
  src/sessions/     the session list
    model/          Session, Status, Place and the other values sent to the UI
    labels.rs       titles given in Pult and the archive (`sessions.json`): lenient
                    reading, id and title checks, saving
    resolve/        merging history, registry, tmux, hook records, jobs and labels into
                    rows: title, project, describing process, hook status, last activity,
                    archived, job; spare background workers and bare continuations
                    get no row
    snapshot/       one call that reads every source and returns the list; edit.rs holds
                    what the user changes from the list (seen, rename, archive),
                    cleanup.rs the housekeeping (old hook records, seen times and labels
                    of conversations that are gone)
    pick/           the order of the CLI picker: this folder first, running before stopped
  src/launch/       the "never a second copy" rule: the pure decision what a click does
                    (attach, elsewhere, start, unknown), argument vectors, finding `claude`,
                    and the launcher that carries a start out behind a re-check;
    remove.rs       "Remove": may a stopped background session be removed, and
                    `claude rm <job-id>` as one argument vector
    target.rs       the word after `pult attach`: a Pult session number or a session id
    hint.rs         the `pult attach …` command that gets a session in another terminal
    by_target.rs    opening what `pult attach` names (a number is only attached to)
  src/testing/      helpers shared by tests in every crate (`testing` feature): private tmux
                    server, temp folder, fake home, fake process table, stand-in program
crates/core/tests/fixtures/  synthetic sample files shared by tests; statuses.json keeps the
                    Rust and UI status lists in sync
crates/cli/         the `pult` command, a thin layer over pult-core
  src/main.rs       reads the environment, builds the context, exits with the code
  src/cli.rs        the commands and their argument parsing
  src/run.rs        dispatches a parsed command
  src/context.rs    what the commands get from the outside world (injected, faked in tests)
  src/commands/     one file per command (help, list, hook, hooks, attach, new, pick)
  src/connect.rs    attaching this terminal to an opened session, or switching the tmux
                    client when already inside tmux
  src/picker/       the picker: its items, key decoding, the pure state, one frame as ANSI
                    text, the loop, and the screens (plain streams in tests, the real
                    terminal driven by `stty`)
  src/output.rs     text formatting of a session row
  src/test_support/ helpers for the crate's unit tests: fake home and context, a command
                    line run with its output captured, a folder snapshot, stand-ins for
                    tmux and `stty`
crates/cli/tests/   the real `pult` binary run end to end (binary.rs, picker.rs)
src-tauri/          the desktop app: window, plugins, and commands that call pult-core
  tauri.conf.json   the window, the CSP and the bundle (identifier `app.pult.desktop`)
  capabilities/     default.json: what the window may call (title bar drag and zoom,
                    notifications, the folder picker)
  build.rs          generates the Tauri context (config, capabilities, icons) at build time
  src/main.rs       window bootstrap and the exit handler
  src/app.rs        the shared state built from the environment
  src/editor.rs     "Open in VS Code": the folder in VS Code, the attach command on the
                    clipboard
  src/commands/     the IPC surface, thin: app, sessions (including `session_rename`,
                    `session_archive` and `session_remove`), prefs (`prefs_get`,
                    `prefs_set`), terminal, editor (`open_in_editor`)
  src/sessions/     the live list for the window: the feed (sends only when the list
                    changed), opening through the launcher, and the file watcher
                    (path filter, debounce, watched folders)
  src/terminal/     PTYs: spawn, coalesced output, queued input, resize, close; the table
                    of open terminals; the `tmux attach` command; link checking
  src/test_support/ helpers shared by the app's tests: temp home with fixtures, recorders
                    for PTY output, terminal channels and session lists
  tests/config.rs   guards on tauri.conf.json and the capabilities (CSP, no updater)
src-tauri/icons/    app icons, generated from icon-source.svg with `tauri icon` (macOS sizes
                    kept)
ui/index.html       the page the window loads: one `#app` element and the entry script
ui/src/main.ts      the entry point: global styles, then App mounted into `#app`
ui/src/App.svelte   the window shell: wires the workspace, the clock, the version and the
                    window shortcuts into the sidebar, the main pane and the dialogs
ui/src/lib/         UI logic and types, unit-tested; dependencies point one way:
                    components -> sessions/, terminal/ -> backend/, ui/
  backend/          thin wrappers over Rust commands and Tauri plugins (types only from
                    lib): app (version), sessions (`watch_sessions`, `session_open`,
                    `session_new`, `session_seen`, `session_rename`, `session_archive`,
                    `session_remove`),
                    prefs (`prefs_get`, `prefs_set`, the defaults), terminal (PTY
                    open/write/resize/close, open a link), folder (the system picker),
                    notify (system notifications), editor (Open in VS Code)
  sessions/         the session domain; workspace.svelte.ts wires the list, the opener, the
                    dialogs, the shortcuts, seen turns and notifications together
    model/          the Session type, status, run state, tags and place notes, lamps,
                    the subagent counter text, the background job's line (job.ts)
    list/           the live list state, selection, grouping, search, current vs history,
                    which titles need a second line, which finished turn to mark as seen,
                    who newly waits for the user, the folded project folders kept across
                    restarts (collapsed.ts); visible.ts (archive, search, grouping, folded
                    folders and each project's history applied: the order ⌘1 … ⌘9 follow)
                    and view.svelte.ts (the sidebar's reactive view)
    labels/         the header's Rename (what is edited and saved), Archive / Unarchive
                    (its label and why it is disabled) and Remove (the same, plus the
                    two-step confirm in remover.svelte.ts)
    open/           opening the selected session, the pane state and its note, Open in
                    VS Code (editor.ts)
    new/            starting a session: folders, launch options split into arguments,
                    warnings, the dialog's form state
  terminal/         xterm.js side: dependencies, mounting and teardown, options and theme
                    from tokens, macOS keys, links, renderer choice, resize debouncing,
                    the connection note, the pool of attached terminals
  ui/               generic view helpers: shortcuts, the ⌘ hints, the header notice, the
                    preferences state, the settings dialog's draft, focus trap, list keys,
                    the clock, relative time, the version label, error text
ui/src/components/  UI views (Svelte components), by feature, each with its test beside it
  sidebar/          Sidebar, SearchField, SessionGroup, SessionRow, NewSessionButton,
                    SettingsButton
  pane/             SessionPane (the main column), Header, TitleEditor, PaneNote, EmptyState
  terminal/         Terminal (one xterm.js on a tmux client), TerminalPool
  dialogs/          NewSessionDialog and its parts: FolderList, LaunchOptions, StartNotes,
                    DialogActions; SettingsDialog
  shared/           pieces used across features: Modal, Lamp, SessionTags, Kbd
ui/src/styles/      global CSS: tokens.css (all design tokens), fonts.css, base.css (resets and
                    utility classes), controls.css (field label and dialog buttons)
ui/src/testing/     helpers shared by UI tests (synthetic sessions, fake session watch, fake
                    xterm.js and terminal backend)
ui/public/fonts/    bundled Onest and JetBrains Mono (OFL), with sources and checksums
scripts/            check.sh (all checks), coverage.sh (Rust coverage) and bundle.sh (build and
                    install the app)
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
one short record per conversation in `~/.pult/state/`. It stores the last event, the status
and when it changed, the tool name and a short detail (the start of a command, a file
path), the working folder, the handler's parent pid (informational, never used to kill
anything), the tmux pane, the error type and text of a failed turn (at most 200
characters), the number of running subagents and whether the session ended — never
prompts, messages, file contents or tool results. It uses no network and always exits 0;
every entry except `SessionStart` runs asynchronously, so it cannot slow a session down.
A session whose turn has ended stays "working" while a subagent it started still runs;
it shows "done" once the last one stops. Subagents that moved on with a conversation
continued in a background session no longer count for the old one.

On `SessionStart` the handler also checks Claude Code's registry for another live `claude`
process (pid and start time must match) that already runs the same conversation, leaving
out the `claude` that fired the hook. If there is one, it prints a single warning, which
Claude Code shows in the new copy: where the conversation already runs and how to get
there (`pult attach 3`, or `tmux attach -t <name>` for a tmux session Pult does not own).
Otherwise it prints nothing. The only programs it runs are `ps` lookups for that check.

```
pult hooks status            are the hooks installed
pult hooks install           show the exact change to ~/.claude/settings.json, write nothing
pult hooks install --yes     copy the handler to ~/.pult/bin/pult, back the settings file
                             up beside it, add the entries
pult hooks uninstall [--yes] the same for removing them
```

Existing hooks and every other setting are left as they are; Pult's entries are recognised
by their command string.

## Command line

```
pult                          the picker (the same as `pult pick`)
pult pick                     choose a session, or a new one in this folder, and open it here
pult list [--json]            print every session: status, place, project, title, last
                              activity; or the list as JSON
pult attach <n|id>            open a session here: a Pult session number (3 for pult-3), a
                              session id or an id prefix
pult new [-- <claude flags>]  start a new conversation in this folder; the flags go to claude
pult hook                     the handler Claude Code's hooks run; not for manual use
pult hooks status|install|uninstall [--yes]   see Hooks
pult -h | --help              the usage
pult -V | --version           the version
```

An id prefix needs at least 4 characters and must match exactly one session; a word made
only of digits is always read as a session number, so a prefix of digits alone is not
accepted. `pult new` refuses the flags that would resume or name an existing conversation
(`--resume`, `--continue`, `--session-id`, `-r`, `-c`, also as `--flag=value` or inside a
cluster of short flags); `pult attach` is the way to an existing one.

Opening goes through the same launcher as the app: a running session is attached to, a
stopped one is resumed in a new tmux session, and a session that runs in a plain terminal
is never started a second time. Outside tmux `pult` attaches this terminal to the session;
inside tmux it switches the current client to it instead of nesting tmux.

The picker shows "New session here" first, then the sessions of the current folder, then
the rest. Keys: the arrows (or Ctrl-P / Ctrl-N), PgUp / PgDn and Home / End move; typing
filters; Backspace erases; Enter opens; Esc clears the filter, then quits; Ctrl-C quits.
It needs a terminal: when standard input is not one, it says so and starts nothing (use
`pult list` and `pult attach` there).

### tmux popup

To open the picker in a tmux popup, a user may add a line like this to their own tmux
configuration:

```
bind-key <key> display-popup -E "<path to pult> pick"
```

Pult never edits the tmux configuration and never binds keys by itself.

## Window

```
⌘1 … ⌘9   open the nth session in the list as shown (hints appear on the rows while ⌘ is held)
⌘0        open the session that has waited longest for the user
⌘K        search
⌘N        new session
⌘,        settings
```

- Rename: the header's "Rename" button, or a double click on the title. The name is Pult's
  own, kept in `~/.pult/sessions.json`; Claude Code's files are never written, so `/resume`
  inside Claude Code still shows Claude Code's title. An empty name brings that title back.
- Current sessions and history: the list shows what is current — every running session and
  every conversation that has a Claude Code background job, with the job's one-line result
  ("Done · …", "Needs input · …") under the title. Every project with a current session
  gets its heading, counting its current sessions; below them a "History (N)" button shows
  that project's older conversations (not archived) under its current ones, and "Hide
  history" folds them again, each project on its own. A project with nothing current of
  its own is left out (its waiting session still shows under "Needs you"); the search, the
  selected session or "Archived" brings it back. Each project is a folder: a click on its
  heading folds it to just the heading and opens it again, and the folded ones are
  remembered across restarts; while searching every folder is open. The selected session
  stays shown either way; the search finds every match, history included. Claude Code's
  spare background workers (kept warm for the next background job, with no job state and
  no history yet) are not listed; one shows up once a background job takes it. Nor is a
  background session a conversation was continued in, until it has a conversation of its
  own.
- Sessions with the same title in one project get a second line (the generated title or the
  first prompt) that tells them apart.
- Archive / Unarchive: the button on a row (shown on hover or keyboard focus) or in the
  header, for stopped sessions only. Archived sessions are hidden behind the "Archived (N)"
  toggle at the bottom of the list; one that runs again is listed again. The `pult` picker
  leaves archived sessions out.
- Remove: the header button of a stopped background session (one with a job line). The
  first click asks "Confirm remove", the second, within 4 seconds, runs Claude Code's own
  `claude rm <job-id>`: the session leaves Claude Code's list of background sessions and
  its worktree is deleted when Claude Code finds that safe (it refuses, and Pult shows why,
  when the worktree holds uncommitted or unpushed work). The conversation is kept: Pult
  lists it under History and `claude --resume` still finds it. No force option is passed.
- Settings: Option as Meta, the terminal renderer (WebGL or DOM) and notifications. They
  are kept in `~/.pult/prefs.json`.

## Open in VS Code

The pane header's "Open in VS Code" opens the session's project folder in Visual Studio
Code and copies the command that gets the same session in another terminal
(`pult attach 3`, or `pult attach <session id>`) to the clipboard, to be pasted into the
VS Code terminal. Sessions that run in a plain terminal or as background jobs get the
folder only.

## Terminal

The main pane runs `tmux attach` in a PTY and shows it with xterm.js (WebGL renderer, DOM
renderer as the fallback or when chosen in Settings). Output reaches the window as raw
bytes over a Tauri channel. Closing the window or the app only detaches the tmux client;
the session keeps running.

- Keys: Shift+Enter sends a new line to Claude Code (ESC + CR); Option works as Meta by
  default, so Option combinations reach Claude Code and tmux (and Option no longer types
  special characters in the terminal; Settings turns this off); ⌘← / ⌘→ / ⌘⌫ go to line
  start / end and delete to line start; ⌘A selects all of the terminal in xterm.js; other
  ⌘ keys belong to the app and the menu.
- Mouse: tmux has the mouse. A plain drag selects in tmux (or in Claude Code) as in any
  terminal; Option-drag selects in xterm.js instead, and ⌘C copies that selection. ⌘V
  pastes as bracketed paste.
- Links open in the default browser on ⌘-click, `http` and `https` only.
- Pult sets `status off` and `window-size latest` on the sessions it owns and never edits
  `~/.tmux.conf`.

## Files Pult writes

Everything lives in `~/.pult/`; Claude Code's own files are only read. The one exception is
which project folders are folded in the sidebar: the window keeps that in its webview's
`localStorage`.

```
cache/index.json   the history index cache
state/             the hook records, one per conversation
seen.json          which finished turns the user has seen
sessions.json      titles given in Pult and the archive
prefs.json         the settings
bin/pult           the hook handler, copied by `pult hooks install --yes`
```

Outside it, only `pult hooks install --yes` and `pult hooks uninstall --yes` write: Pult's
entries in `~/.claude/settings.json`, after a backup beside it.

## Development

Prerequisites:

- macOS, tmux and the Xcode Command Line Tools.
- Claude Code (`claude`), installed and logged in. Pult looks for it on `PATH`, then in
  `~/.local/bin/`, `~/.claude/local/`, `/opt/homebrew/bin/` and `/usr/local/bin/`.
- Rust via rustup (the toolchain is pinned in `rust-toolchain.toml`).
- Node.js 22.22.2+ (22.x), 24.15+ (24.x) or 26+, the narrowest `engines` range among the UI
  dependencies, and a recent npm that knows `min-release-age` in `.npmrc` (an older one
  ignores that setting).
- For coverage: `cargo install --locked cargo-llvm-cov@0.9.1`.

```sh
npm ci                     # install UI dependencies (install scripts are disabled in .npmrc)
npm run tauri dev          # run the app with the Vite dev server on port 1420
npm run build              # build the UI into dist/
npx vite preview           # serve dist/ on port 1421 with the app's production CSP
cargo build -p pult-app    # build the app binary
scripts/check.sh           # format, clippy, Rust tests, svelte-check, UI tests with coverage
                           # (the tmux tests need tmux and use private servers only)
scripts/coverage.sh        # Rust line coverage with a minimum threshold
scripts/bundle.sh          # build Pult.app and install it into /Applications
```

### Build the app

`scripts/bundle.sh` builds `target/release/bundle/macos/Pult.app`, checks its signature and
replaces `/Applications/Pult.app`; `--no-install` stops after the check, and `--help` lists
the options. It refuses to install while Pult is running, so quit Pult first.

- The app is ad-hoc signed (as `app.pult.desktop`), not signed or notarized by Apple. If
  macOS refuses to open it the first time, right-click it in Finder and choose Open.
- Started from Finder or the Dock, such apps get a minimal `PATH` and no `LANG`. Pult then
  asks your login shell for both (once, with a 3 s limit; a UTF-8 `LANG` is used if it has
  none), so a tmux server it starts and every `claude` in it see your usual tools. tmux and
  `claude` are also looked for in the usual install folders.
- There is no updater: to update, pull, run `scripts/bundle.sh` again, rebuild the command
  line (below) and run `pult hooks install --yes` once more, which refreshes the hook
  handler at `~/.pult/bin/pult`.

### Install the command line

```sh
cargo build --release -p pult-cli   # builds target/release/pult
```

Put `target/release/pult` on your `PATH`: copy it, or link it, into a folder that is on
`PATH`. Then `pult hooks install` shows the change to `~/.claude/settings.json` and writes
nothing; `pult hooks install --yes` makes it. That step also copies the running `pult` to
`~/.pult/bin/pult`, which is the program the hooks call, so the hooks keep working even if
the build folder is cleaned.

### Uninstall

1. `pult hooks uninstall --yes` removes Pult's entries from `~/.claude/settings.json`
   (after a backup beside it, `settings.json.pult-backup-<time>`). It leaves the handler
   binary `~/.pult/bin/pult` in place.
2. Quit Pult and delete `/Applications/Pult.app`, the folder `~/.pult/` and the `pult` you
   put on `PATH`.
3. Delete the app's webview data, `~/Library/WebKit/app.pult.desktop`, and, if present,
   `~/Library/Caches/app.pult.desktop` (and `pult-app` in both folders, left by a
   development run such as `npm run tauri dev`).
4. The settings backups Pult made can go once you no longer need them.

## Licence

MIT — see `LICENSE`. The bundled fonts, Onest and JetBrains Mono, are under the SIL Open
Font License 1.1 (the licence texts are in `ui/public/fonts/`).
