// Arrow-key movement in a single-select list: which option a key highlights next.

/**
 * The option index after `key` in a list of `count`, starting from `index` (null when none
 * is highlighted), or null when the key does not move. Arrows stop at the ends.
 */
export function moveIndex(index: number | null, count: number, key: string): number | null {
  if (count === 0) return null;
  switch (key) {
    case "ArrowDown":
      return index === null ? 0 : Math.min(index + 1, count - 1);
    case "ArrowUp":
      return index === null ? count - 1 : Math.max(index - 1, 0);
    case "Home":
      return 0;
    case "End":
      return count - 1;
    default:
      return null;
  }
}
