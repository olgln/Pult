// Tests for starting a new session: recent folders, short paths, splitting launch options, warnings, the session_new wrapper.
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, describe, expect, it } from "vitest";
import {
  CHANNELS_WARNING,
  RESUME_WARNING,
  folderName,
  launchWarnings,
  newSession,
  recentFolders,
  shortPath,
  splitArgs,
  withFolder,
} from "./new";
import type { Opened } from "./open";
import { NOW, makeSession } from "../../testing/session";

afterEach(() => clearMocks());

describe("recentFolders", () => {
  it("lists each folder once, most recently active first, without unknown folders", () => {
    const sessions = [
      makeSession({ id: "a", cwd: "/home/dev/acme-api", project: "acme-api", since: NOW - 3 }),
      makeSession({ id: "b", cwd: "/home/dev/docs-site", project: "docs-site", since: NOW - 1 }),
      makeSession({ id: "c", cwd: null, project: "lost", since: NOW }),
      makeSession({ id: "d", cwd: "/home/dev/acme-api", project: "acme-api", since: NOW - 2 }),
    ];
    expect(recentFolders(sessions)).toEqual([
      { cwd: "/home/dev/docs-site", project: "docs-site" },
      { cwd: "/home/dev/acme-api", project: "acme-api" },
    ]);
    expect(sessions.map((s) => s.id)).toEqual(["a", "b", "c", "d"]); // not sorted in place
  });

  it("keeps at most `limit` folders, eight by default", () => {
    const sessions = Array.from({ length: 10 }, (_, i) =>
      makeSession({ id: `s${i}`, cwd: `/work/p${i}`, project: `p${i}`, since: NOW - i }),
    );
    expect(recentFolders(sessions).map((f) => f.project)).toEqual(
      ["p0", "p1", "p2", "p3", "p4", "p5", "p6", "p7"],
    );
    expect(recentFolders(sessions, 2).map((f) => f.project)).toEqual(["p0", "p1"]);
    expect(recentFolders([])).toEqual([]);
  });
});

describe("folderName", () => {
  it("is the last part of the path", () => {
    expect(folderName("/home/dev/acme-api")).toBe("acme-api");
    expect(folderName("/home/dev/acme-api/")).toBe("acme-api");
    expect(folderName("/")).toBe("/");
  });
});

describe("withFolder", () => {
  const recent = [{ cwd: "/home/dev/acme-api", project: "acme-api" }];

  it("puts a chosen folder that is not listed first", () => {
    expect(withFolder(recent, "/home/dev/new-tool")).toEqual([
      { cwd: "/home/dev/new-tool", project: "new-tool" },
      ...recent,
    ]);
  });

  it("keeps the list as it is for a listed folder or none", () => {
    expect(withFolder(recent, "/home/dev/acme-api")).toEqual(recent);
    expect(withFolder(recent, null)).toEqual(recent);
  });
});

describe("shortPath", () => {
  it("shows a home folder prefix as ~", () => {
    expect(shortPath(`/${"Users"}/dev/work/acme-api`)).toBe("~/work/acme-api");
    expect(shortPath("/home/dev/acme-api")).toBe("~/acme-api");
    expect(shortPath("/home/dev")).toBe("~");
  });

  it("leaves other paths alone", () => {
    expect(shortPath("/work/acme-api")).toBe("/work/acme-api");
    expect(shortPath("/srv/home/dev/acme-api")).toBe("/srv/home/dev/acme-api");
    expect(shortPath("/Users")).toBe("/Users");
    expect(shortPath("/home/")).toBe("/home/");
  });
});

describe("splitArgs", () => {
  const args = (text: string) => {
    const split = splitArgs(text);
    if (!split.ok) throw new Error(split.error);
    return split.args;
  };

  it("splits on any whitespace and ignores it at the ends", () => {
    expect(args("")).toEqual([]);
    expect(args("   ")).toEqual([]);
    expect(args("  --model  opus\t--verbose\n")).toEqual(["--model", "opus", "--verbose"]);
  });

  it("groups single quotes literally", () => {
    expect(args(`--append-system-prompt 'Be brief. "No" $HOME \\n'`)).toEqual([
      "--append-system-prompt",
      'Be brief. "No" $HOME \\n',
    ]);
    expect(args("''")).toEqual([""]);
    expect(args("a'b c'd")).toEqual(["ab cd"]);
  });

  it("groups double quotes, with backslash escapes for \" \\ $ ` only", () => {
    expect(args(`"say \\"hi\\"" "a\\\\b" "\\$x" "\\\`y" "\\n"`)).toEqual([
      'say "hi"',
      "a\\b",
      "$x",
      "`y",
      "\\n",
    ]);
    expect(args(`"" x`)).toEqual(["", "x"]);
    expect(args(`--name="two words"`)).toEqual(["--name=two words"]);
  });

  it("escapes any character with a backslash outside quotes", () => {
    expect(args("two\\ words \\'q\\' \\\\")).toEqual(["two words", "'q'", "\\"]);
  });

  it("expands nothing", () => {
    expect(args("$HOME ~ *.ts $(date)")).toEqual(["$HOME", "~", "*.ts", "$(date)"]);
  });

  it("reports an unclosed quote or a trailing backslash instead of throwing", () => {
    expect(splitArgs("--model 'opus")).toEqual({
      ok: false,
      error: "A single quote is not closed.",
    });
    expect(splitArgs('--model "opus')).toEqual({
      ok: false,
      error: "A double quote is not closed.",
    });
    expect(splitArgs('"opus\\')).toEqual({ ok: false, error: "A double quote is not closed." });
    expect(splitArgs("opus\\")).toEqual({
      ok: false,
      error: "The options end with a backslash.",
    });
  });
});

describe("launchWarnings", () => {
  it("has none for plain options", () => {
    expect(launchWarnings([])).toEqual([]);
    expect(launchWarnings(["--model", "opus", "--channelsx", "--resumed", "-rc"])).toEqual([]);
  });

  it("warns about a channel, with or without a value", () => {
    expect(launchWarnings(["--channels", "plugin:chat"])).toEqual([CHANNELS_WARNING]);
    expect(launchWarnings(["--channels=plugin:chat"])).toEqual([CHANNELS_WARNING]);
    expect(CHANNELS_WARNING.blocking).toBe(false);
  });

  it("blocks resuming flags", () => {
    for (const flag of ["--resume", "-r", "--continue", "-c", "--session-id", "--resume=abc"]) {
      expect(launchWarnings(["--model", "opus", flag])).toEqual([RESUME_WARNING]);
    }
    expect(RESUME_WARNING.blocking).toBe(true);
  });

  it("gives both warnings when both apply", () => {
    expect(launchWarnings(["-c", "--channels", "x"])).toEqual([CHANNELS_WARNING, RESUME_WARNING]);
  });
});

describe("newSession", () => {
  it("invokes session_new with the folder and the extra arguments, even when there are none", async () => {
    const calls: [string, unknown][] = [];
    const answer: Opened = { result: "attach", tmuxSession: "pult-acme-api", started: true };
    mockIPC((cmd, args) => {
      calls.push([cmd, args]);
      return answer;
    });
    await expect(newSession("/home/dev/acme-api", [])).resolves.toEqual(answer);
    await newSession("/home/dev/acme-api", ["--model", "opus"]);
    expect(calls).toEqual([
      ["session_new", { cwd: "/home/dev/acme-api", extra: [] }],
      ["session_new", { cwd: "/home/dev/acme-api", extra: ["--model", "opus"] }],
    ]);
  });

  it("passes the backend's refusal and an internal failure through", async () => {
    mockIPC(() => ({ result: "unknown", message: "The folder does not exist." }));
    await expect(newSession("/home/dev/gone", [])).resolves.toEqual({
      result: "unknown",
      message: "The folder does not exist.",
    });
    mockIPC(() => {
      throw "tmux failed";
    });
    await expect(newSession("/home/dev/acme-api", [])).rejects.toBe("tmux failed");
  });
});
