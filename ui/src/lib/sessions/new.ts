// Starting a new session (`session_new`): recent folders, the launch options as an argument vector, and warnings about them.
import { invoke } from "@tauri-apps/api/core";
import type { Opened } from "./open";
import type { Session } from "./session";

/** A folder offered in the "New session" dialog. */
export interface Folder {
  cwd: string;
  /** Display name of the project folder. */
  project: string;
}

/** The distinct folders of `sessions`, most recently active first, at most `limit`. */
export function recentFolders(sessions: readonly Session[], limit = 8): Folder[] {
  const folders: Folder[] = [];
  const seen = new Set<string>();
  for (const session of [...sessions].sort((a, b) => b.since - a.since)) {
    if (session.cwd === null || seen.has(session.cwd)) continue;
    seen.add(session.cwd);
    folders.push({ cwd: session.cwd, project: session.project });
  }
  return folders.slice(0, limit);
}

/** The last part of a folder path as its display name, e.g. `acme-api`. */
export function folderName(path: string): string {
  return path.split("/").filter((part) => part !== "").at(-1) ?? path;
}

/** `folders` with `cwd` first when it is not among them (a folder chosen in the picker). */
export function withFolder(folders: readonly Folder[], cwd: string | null): Folder[] {
  if (cwd === null || folders.some((f) => f.cwd === cwd)) return [...folders];
  return [{ cwd, project: folderName(cwd) }, ...folders];
}

/** A home folder at the start of a path: `Users/<name>` (macOS) or `home/<name>`. */
const HOME = /^\/(?:Users|home)\/[^/]+(?=\/|$)/;

/** The path with a home folder prefix shown as `~`, e.g. `~/work/acme-api`. */
export function shortPath(path: string): string {
  return path.replace(HOME, "~");
}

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

/** A warning shown before starting; a `blocking` one disables Start. */
export interface LaunchWarning {
  text: string;
  blocking: boolean;
}

export const CHANNELS_WARNING: LaunchWarning = {
  text: "Only one process can poll a bot. Do not start a second session with the same channel.",
  blocking: false,
};

export const RESUME_WARNING: LaunchWarning = {
  text: "Resuming is done by clicking a session in the list, not here.",
  blocking: true,
};

const RESUME_FLAGS = ["--resume", "-r", "--continue", "-c", "--session-id"];

/** Whether `arg` is `flag`, alone or as `flag=value`. */
function isFlag(arg: string, flag: string): boolean {
  return arg === flag || arg.startsWith(`${flag}=`);
}

/** The warnings for these launch options: a channel, and resuming (which the backend refuses too). */
export function launchWarnings(args: readonly string[]): LaunchWarning[] {
  const warnings: LaunchWarning[] = [];
  if (args.some((a) => isFlag(a, "--channels"))) warnings.push(CHANNELS_WARNING);
  if (args.some((a) => RESUME_FLAGS.some((flag) => isFlag(a, flag)))) {
    warnings.push(RESUME_WARNING);
  }
  return warnings;
}

/**
 * Asks the backend to start a new session in `cwd` with the extra arguments `extra`. It
 * attaches to the new tmux session, or says why it did not start one. Rejects only on an
 * internal failure.
 */
export function newSession(cwd: string, extra: readonly string[]): Promise<Opened> {
  return invoke<Opened>("session_new", { cwd, extra: [...extra] });
}
