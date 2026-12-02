// Opens the selected session once per selection through `session_open`, shows a newly started one, and drives the pane state and the terminal pool.
import { openSession, type Opened } from "../../backend/sessions";
import { EMPTY_POOL, endInPool, hasLive, hidePool, showInPool, type Pool } from "../../terminal/pool";
import { errorText } from "../../ui/errors";
import type { Session } from "../model/session";
import { NO_PANE, type Pane } from "./pane";

export type OpenSession = (id: string) => Promise<Opened>;

/**
 * Whether an automatic selection may open the session by itself: it already runs in tmux,
 * so opening it only attaches. Anything else waits for an explicit click.
 */
export function runsInTmux(session: Session): boolean {
  return session.liveness === "alive" && session.tmuxSession !== null;
}

export class SessionOpener {
  pane = $state.raw<Pane>(NO_PANE);
  pool = $state.raw<Pool>(EMPTY_POOL);

  readonly #open: OpenSession;
  #current: Session | null = null;
  /** Bumped by every open and selection change; an answer to an older one is ignored. */
  #request = 0;
  /** The tmux session of each session's last attach, to show a pooled terminal at once. */
  readonly #attached = new Map<string, string>();

  constructor(open: OpenSession = openSession) {
    this.#open = open;
  }

  /**
   * The selection is now `session`. `explicit` for a click or Enter on its row: that always
   * opens a newly selected session, and opens the same one again unless it is opening or
   * attached. An automatic selection opens only a session that already runs in tmux.
   */
  select(session: Session | null, explicit: boolean): void {
    // Still nothing selected: a new session's terminal (if shown) stays.
    if (session === null && this.#current === null) return;
    const same = session !== null && session.id === this.#current?.id;
    this.#current = session;
    if (same) {
      if (explicit && this.#reopenable()) this.open();
    } else if (session === null) {
      this.#request += 1;
      this.#showNote(NO_PANE);
    } else if (explicit || runsInTmux(session)) {
      this.open();
    } else {
      this.#request += 1;
      this.#showNote({ kind: "idle", id: session.id });
    }
  }

  /** Opens the selected session: a row click, "Open session", "Try again", "Reconnect". */
  open(): void {
    const session = this.#current;
    if (!session) {
      // "Reconnect" on a new session's terminal attaches to its tmux session again.
      if (this.pane.kind === "new") this.showNew(this.pane.tmuxSession);
      return;
    }
    const request = ++this.#request;
    const { id } = session;
    const known = this.#attached.get(id) ?? session.tmuxSession;
    if (known !== null && hasLive(this.pool, known)) {
      this.#showTerminal(id, known);
    } else {
      this.#showNote({ kind: "opening", id });
    }
    this.#open(id).then(
      (opened) => {
        if (request === this.#request) this.#apply(id, opened);
      },
      (error: unknown) => {
        if (request === this.#request) {
          this.#showNote({ kind: "failed", id, message: errorText(error) });
        }
      },
    );
  }

  /**
   * Shows the terminal of a session that `session_new` just started in `tmuxSession`, with
   * nothing selected until its row appears (see `newRow`). Any pending open is ignored.
   */
  showNew(tmuxSession: string): void {
    this.#request += 1;
    this.#current = null;
    this.pane = { kind: "new", tmuxSession };
    this.pool = showInPool(this.pool, tmuxSession);
  }

  /** The id of the row of the shown new session, once it is in `sessions` and runs in its tmux session. */
  newRow(sessions: readonly Session[]): string | null {
    const pane = this.pane;
    if (pane.kind !== "new") return null;
    return sessions.find((s) => runsInTmux(s) && s.tmuxSession === pane.tmuxSession)?.id ?? null;
  }

  /** The pooled terminal `key` ended (detached, exited, or it could not open). */
  ended(key: number): void {
    this.pool = endInPool(this.pool, key);
  }

  #reopenable(): boolean {
    const pane = this.pane;
    if (pane.kind === "terminal") return !hasLive(this.pool, pane.tmuxSession);
    return pane.kind !== "opening";
  }

  #apply(id: string, opened: Opened): void {
    if (opened.result === "attach") {
      this.#attached.set(id, opened.tmuxSession);
      this.#showTerminal(id, opened.tmuxSession);
    } else {
      this.#showNote({ kind: "message", id, text: opened.message });
    }
  }

  #showTerminal(id: string, tmuxSession: string): void {
    this.pane = { kind: "terminal", id, tmuxSession };
    this.pool = showInPool(this.pool, tmuxSession);
  }

  #showNote(pane: Pane): void {
    this.pane = pane;
    this.pool = hidePool(this.pool);
  }
}
