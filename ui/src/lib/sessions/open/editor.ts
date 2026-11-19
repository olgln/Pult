// Opens a session's folder in VS Code through `open_in_editor` and puts a line in the header notice: what was copied, or why it failed.
import { openInEditor, type EditorHandoff } from "../../backend/editor";
import { errorText } from "../../ui/errors";
import type { HeaderNotice } from "../../ui/notice.svelte";

export type OpenInEditor = (id: string) => Promise<EditorHandoff>;

/** What the header says after VS Code was opened. */
export function handoffText({ copied }: EditorHandoff): string {
  if (copied === null) return "Opened in VS Code.";
  return `Opened in VS Code. Copied: ${copied} — paste it in the VS Code terminal.`;
}

export class EditorOpener {
  readonly #notice: HeaderNotice;
  readonly #open: OpenInEditor;
  #running = false;

  constructor(notice: HeaderNotice, open: OpenInEditor = openInEditor) {
    this.#notice = notice;
    this.#open = open;
  }

  /** Opens session `id` in VS Code; ignored while an earlier call is still running. */
  async run(id: string): Promise<void> {
    if (this.#running) return;
    this.#running = true;
    try {
      this.#notice.show({ id, text: handoffText(await this.#open(id)), error: false });
    } catch (error) {
      this.#notice.show({ id, text: errorText(error), error: true });
    }
    this.#running = false;
  }
}
