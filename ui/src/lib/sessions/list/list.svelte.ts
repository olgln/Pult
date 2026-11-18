// The live session list as reactive state: loading, ready or unavailable, with the selection kept across updates.
import { watchSessions } from "../../backend/sessions";
import { errorText } from "../../ui/errors";
import { nextSelection } from "./selection";
import type { Session } from "../model/session";

/** `loading` until the first list, `unavailable` when the subscription failed. */
export type ListState = "loading" | "ready" | "unavailable";

export type Watch = (onChange: (sessions: Session[]) => void) => Promise<void>;

export class SessionList {
  state = $state<ListState>("loading");
  sessions = $state.raw<Session[]>([]);
  /** Why the list is unavailable. */
  error = $state<string | null>(null);
  selectedId = $state<string | null>(null);
  readonly selected = $derived(this.sessions.find((s) => s.id === this.selectedId) ?? null);

  readonly #watch: Watch;

  constructor(watch: Watch = watchSessions) {
    this.#watch = watch;
  }

  /** Subscribes once; call when the window mounts. */
  start(): void {
    this.#watch((sessions) => this.update(sessions)).catch((error: unknown) => {
      this.state = "unavailable";
      this.error = errorText(error);
    });
  }

  select(id: string): void {
    this.selectedId = id;
  }

  /** Selects nothing; later lists keep it so. */
  deselect(): void {
    this.selectedId = null;
  }

  private update(sessions: Session[]): void {
    this.selectedId = nextSelection(this.selectedId, sessions, this.state === "loading");
    this.sessions = sessions;
    this.state = "ready";
  }
}
