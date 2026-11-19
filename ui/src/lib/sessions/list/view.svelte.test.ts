// Tests for the sidebar's view of the list: it follows the list, the search, the expanded groups, the history toggle and the archive; its empty note; the same-titled sessions.
import { describe, expect, it } from "vitest";
import { NOW, makeSession, stoppedSession } from "../../../testing/session";
import { ListView, type ListSource } from "./view.svelte";
import type { Session } from "../model/session";

const ids = (list: { id: string }[]) => list.map((s) => s.id);

/** A reactive stand-in for `SessionList`. */
class Source implements ListSource {
  sessions = $state.raw<Session[]>([]);
  selectedId = $state<string | null>(null);
}

const history = Array.from({ length: 6 }, (_, i) =>
  stoppedSession({ id: `old${i}`, title: `Old ${i}`, since: NOW - i * 60_000 }),
);

describe("ListView", () => {
  it("starts empty and follows the list and its selection", () => {
    const source = new Source();
    const view = new ListView(source);
    expect(view.emptyNote).toBe("No sessions yet.");
    expect(view.order).toEqual([]);
    source.sessions = [makeSession({ id: "w", status: "needs_you" }), ...history];
    source.selectedId = "old5";
    expect(view.emptyNote).toBeNull();
    expect(view.selectedId).toBe("old5");
    expect(ids(view.order)).toEqual(["w"]);
    view.toggleHistory();
    expect(ids(view.order)).toEqual(["w", "old0", "old1", "old2", "old3", "old4", "old5"]);
  });

  it("hides history until it is shown, with a toggle that counts it and an empty note", () => {
    const source = new Source();
    const view = new ListView(source);
    expect(view.history).toBe(0);
    expect(view.historyToggle).toBeNull();
    source.sessions = [...history, stoppedSession({ id: "shelf", archived: true })];
    expect(view.showHistory).toBe(false);
    expect(view.history).toBe(6);
    expect(view.historyToggle).toBe("History (6)");
    expect(view.order).toEqual([]);
    expect(view.emptyNote).toBe("No current sessions.");
    view.toggleHistory();
    expect(view.showHistory).toBe(true);
    expect(view.historyToggle).toBe("Hide history");
    expect(view.order).toHaveLength(5);
    expect(view.emptyNote).toBeNull();
    view.toggleHistory();
    expect(view.order).toEqual([]);
  });

  it("shows a stopped session with a job record without history", () => {
    const source = new Source();
    source.sessions = [...history, stoppedSession({ id: "bg", job: { id: "0c3f563e", state: "done", summary: null } })];
    const view = new ListView(source);
    expect(ids(view.order)).toEqual(["bg"]);
    expect(view.history).toBe(6);
  });

  it("follows the search and toggles a group open and closed", () => {
    const source = new Source();
    source.sessions = history;
    const view = new ListView(source);
    view.toggleHistory();
    expect(view.order).toHaveLength(5);
    view.toggle("acme-api");
    expect(view.visible.projects[0]!.expanded).toBe(true);
    expect(view.order).toHaveLength(6);
    view.toggle("acme-api");
    expect(view.order).toHaveLength(5);
    view.query = "old 3";
    expect(ids(view.order)).toEqual(["old3"]);
  });

  it("follows the history limit it is given, at once", () => {
    const source = new Source();
    source.sessions = history;
    const limit = new (class {
      value = $state(2);
    })();
    const view = new ListView(source, () => limit.value);
    view.toggleHistory();
    expect(ids(view.order)).toEqual(["old0", "old1"]);
    limit.value = 6;
    expect(view.order).toHaveLength(6);
    expect(view.visible.projects[0]!.limitHides).toBe(0);
  });

  it("says when nothing matches the search", () => {
    const source = new Source();
    source.sessions = history;
    const view = new ListView(source);
    view.query = "nothing like this";
    expect(view.emptyNote).toBe("No sessions match the search.");
  });

  it("hides archived sessions until they are shown, with a toggle that counts them", () => {
    const source = new Source();
    source.sessions = history;
    const view = new ListView(source);
    view.toggleHistory();
    expect(view.archived).toBe(0);
    expect(view.archiveToggle).toBeNull();
    source.sessions = history.map((s, i) => (i < 2 ? s : { ...s, archived: true }));
    expect(view.archived).toBe(4);
    expect(ids(view.order)).toEqual(["old0", "old1"]);
    expect(ids(view.listed)).toEqual(["old0", "old1"]);
    expect(view.archiveToggle).toBe("Archived (4)");
    view.toggleArchived();
    expect(view.showArchived).toBe(true);
    expect(view.order).toHaveLength(5);
    expect(view.listed).toHaveLength(6);
    expect(view.archiveToggle).toBe("Hide archived");
    view.toggleArchived();
    expect(view.showArchived).toBe(false);
  });

  it("says so when every session is archived", () => {
    const source = new Source();
    source.sessions = history.map((s) => ({ ...s, archived: true }));
    const view = new ListView(source);
    expect(view.emptyNote).toBe("Every session is archived.");
    expect(view.archiveToggle).toBe("Archived (6)");
    expect(view.historyToggle).toBeNull();
  });

  it("follows the same-titled sessions of the whole list, hidden ones included", () => {
    const source = new Source();
    const view = new ListView(source);
    expect(view.ambiguous.size).toBe(0);
    source.sessions = [
      makeSession({ id: "a", title: "Fix login" }),
      stoppedSession({ id: "b", title: "Fix login", archived: true }),
    ];
    expect(ids(view.order)).toEqual(["a"]);
    expect([...view.ambiguous].sort()).toEqual(["a", "b"]);
  });
});
