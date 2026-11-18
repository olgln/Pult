// The xterm.js renderer: WebGL when the webview offers it, otherwise (or after a lost context) the DOM renderer.
import type { IDisposable, ITerminalAddon, Terminal } from "@xterm/xterm";

/** The part of the WebGL addon used here. */
export interface WebglLike extends ITerminalAddon {
  onContextLoss(listener: () => void): IDisposable;
}

export type Renderer = "webgl" | "dom";

/**
 * Loads the WebGL renderer into `term`. When creating it fails (no WebGL2) the terminal keeps
 * the DOM renderer; when the GPU context is lost later, the addon is disposed and xterm.js
 * falls back to the DOM renderer by itself.
 */
export function loadRenderer(
  term: Pick<Terminal, "loadAddon">,
  createWebgl: () => WebglLike,
): Renderer {
  try {
    const webgl = createWebgl();
    webgl.onContextLoss(() => webgl.dispose());
    term.loadAddon(webgl);
    return "webgl";
  } catch {
    return "dom";
  }
}
