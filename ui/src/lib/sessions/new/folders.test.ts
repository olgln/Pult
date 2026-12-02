// Tests for the folders of the "New session" dialog: recent folders, folder names, a picked folder, short paths.
import { describe, expect, it } from "vitest";
import { folderName, recentFolders, shortPath, withFolder } from "./folders";
import { NOW, makeSession } from "../../../testing/session";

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
