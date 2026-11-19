// The subagent counter in words, for the session row and the header.

/** `1 subagent working`, `3 subagents working`; null when none is working. */
export function subagentsText(count: number): string | null {
  if (count <= 0) return null;
  return `${count} ${count === 1 ? "subagent" : "subagents"} working`;
}
