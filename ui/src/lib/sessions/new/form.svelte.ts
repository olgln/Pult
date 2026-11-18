// The state of the "New session" dialog: the folders with a picked one, the chosen folder, the launch options and their notes, and starting.
import { errorText } from "../../ui/errors";
import { splitArgs, type SplitArgs } from "./args";
import { withFolder, type Folder } from "./folders";
import { launchWarnings, type LaunchWarning } from "./warnings";

export interface NewSessionDeps {
  /** Recent folders, most recent first; read on every change. */
  folders: () => Folder[];
  /**
   * Starts a session in `cwd` with the extra arguments. Resolves to null when it started,
   * or to why it did not.
   */
  start: (cwd: string, extra: string[]) => Promise<string | null>;
  /** The system folder picker: a path, or null when cancelled. */
  pick: () => Promise<string | null>;
}

export class NewSessionForm {
  readonly #deps: NewSessionDeps;

  /** A folder from the picker; listed first when it is not a recent one. */
  picked = $state<string | null>(null);
  chosen = $state<string | null>(null);
  /** The launch options as typed. */
  options = $state("");
  busy = $state(false);
  /** Why the last start (or the picker) failed. */
  message = $state<string | null>(null);

  /** The folders offered, a picked one first. */
  declare readonly shown: Folder[];
  /** The index of the chosen folder in `shown`, or -1. */
  declare readonly index: number;
  declare readonly split: SplitArgs;
  declare readonly warnings: LaunchWarning[];
  /** What Start sends, or null while a folder is missing or the options are not usable. */
  declare readonly request: { cwd: string; extra: string[] } | null;

  constructor(deps: NewSessionDeps) {
    this.#deps = deps;
    this.shown = $derived(withFolder(this.#deps.folders(), this.picked));
    this.index = $derived(this.shown.findIndex((f) => f.cwd === this.chosen));
    this.split = $derived(splitArgs(this.options));
    this.warnings = $derived(this.split.ok ? launchWarnings(this.split.args) : []);
    this.request = $derived.by(() => {
      const folder = this.index >= 0 ? this.shown[this.index]! : null;
      if (folder === null || !this.split.ok || this.warnings.some((w) => w.blocking)) return null;
      return { cwd: folder.cwd, extra: this.split.args };
    });
  }

  /** Chooses a folder; a new choice clears the last failure. */
  choose(cwd: string): void {
    this.chosen = cwd;
    this.message = null;
  }

  /** The options were edited: the last failure no longer applies. */
  edited(): void {
    this.message = null;
  }

  /** Starts with the current request, unless it is not ready or a start is running. */
  async start(): Promise<void> {
    const ready = this.request;
    if (ready === null || this.busy) return;
    this.busy = true;
    this.message = null;
    try {
      this.message = await this.#deps.start(ready.cwd, ready.extra);
    } catch (error) {
      this.message = `Could not start the session: ${errorText(error)}`;
    } finally {
      this.busy = false;
    }
  }

  /** Opens the folder picker and chooses what it returns. */
  async pickFolder(): Promise<void> {
    try {
      const path = await this.#deps.pick();
      if (path === null) return;
      this.picked = path;
      this.choose(path);
    } catch (error) {
      this.message = `Could not open the folder picker: ${errorText(error)}`;
    }
  }
}
