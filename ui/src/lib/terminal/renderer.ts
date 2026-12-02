// The xterm.js renderer: WebGL when the webview offers it and the setting allows it, otherwise (or after a lost context) the DOM renderer.
import type { IDisposable, ITerminalAddon, Terminal } from "@xterm/xterm";

/** The part of the WebGL addon used here. */
export interface WebglLike extends ITerminalAddon {
  onContextLoss(listener: () => void): IDisposable;
}

export type Renderer = "webgl" | "dom";

/**
 * Loads the WebGL renderer into `term`, unless `preferred` (the "Terminal renderer" setting)
 * is the DOM renderer. When creating it fails (no WebGL2) the terminal keeps the DOM
 * renderer; when the GPU context is lost later, the addon is disposed and xterm.js falls
 * back to the DOM renderer by itself.
 */
export function loadRenderer(
  term: Pick<Terminal, "loadAddon">,
  createWebgl: () => WebglLike,
  preferred: Renderer = "webgl",
): Renderer {
  if (preferred === "dom") return "dom";
  try {
    const webgl = createWebgl();
    webgl.onContextLoss(() => webgl.dispose());
    term.loadAddon(webgl);
    return "webgl";
  } catch {
    return "dom";
  }
}
