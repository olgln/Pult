// Links in the terminal: opened only on ⌘-click, only http and https, through the Rust side.

/** True for an http or https URL with a host. */
export function isWebLink(uri: string): boolean {
  let url: URL;
  try {
    url = new URL(uri);
  } catch {
    return false;
  }
  return (url.protocol === "http:" || url.protocol === "https:") && url.hostname !== "";
}

/**
 * The click handler for detected links and OSC 8 hyperlinks. A plain click is left to the
 * terminal (tmux and Claude Code use the mouse); ⌘-click opens a web link.
 */
export function linkActivator(
  open: (url: string) => Promise<void>,
): (event: MouseEvent, uri: string) => void {
  return (event, uri) => {
    if (!event.metaKey || !isWebLink(uri)) return;
    event.preventDefault();
    // A refused or failed link is logged by the Rust side; nothing to show here.
    open(uri).catch(() => undefined);
  };
}
