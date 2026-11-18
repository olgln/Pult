// The launch options of a new session split into an argument vector, the way a shell would but expanding nothing.

/** The launch options split into arguments, or why they cannot be split. */
export type SplitArgs = { ok: true; args: string[] } | { ok: false; error: string };

/** What a backslash escapes inside double quotes; before anything else it stays as is. */
const DOUBLE_QUOTE_ESCAPES = new Set(['"', "\\", "$", "`"]);

/**
 * Splits `text` into arguments the way a shell does for simple cases: whitespace separates
 * them, single and double quotes group, a backslash escapes outside quotes and (before
 * `"`, `\`, `$`, `` ` ``) inside double quotes. Nothing is expanded: the result is passed
 * as an argument vector, never through a shell.
 */
export function splitArgs(text: string): SplitArgs {
  const args: string[] = [];
  let current = "";
  // An argument exists once anything (even an empty quote) has started it.
  let started = false;
  let i = 0;
  while (i < text.length) {
    const c = text[i]!;
    if (/\s/.test(c)) {
      if (started) args.push(current);
      current = "";
      started = false;
      i += 1;
    } else if (c === "'") {
      const end = text.indexOf("'", i + 1);
      if (end < 0) return { ok: false, error: "A single quote is not closed." };
      current += text.slice(i + 1, end);
      started = true;
      i = end + 1;
    } else if (c === '"') {
      i += 1;
      while (i < text.length && text[i] !== '"') {
        const next = text[i + 1];
        if (text[i] === "\\" && next !== undefined && DOUBLE_QUOTE_ESCAPES.has(next)) {
          current += next;
          i += 2;
        } else {
          current += text[i];
          i += 1;
        }
      }
      if (i >= text.length) return { ok: false, error: "A double quote is not closed." };
      started = true;
      i += 1;
    } else if (c === "\\") {
      const next = text[i + 1];
      if (next === undefined) return { ok: false, error: "The options end with a backslash." };
      current += next;
      started = true;
      i += 2;
    } else {
      current += c;
      started = true;
      i += 1;
    }
  }
  if (started) args.push(current);
  return { ok: true, args };
}
