// Tests for the sidebar's view of the list: it follows the list, the search, each project's history and the archive; its empty note; the same-titled sessions.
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
    expect(ids(view.order)).toEqual(["w", "old5"]);
    view.toggle("acme-api");
    expect(ids(view.order)).toEqual(["w", "old0", "old1", "old2", "old3", "old4", "old5"]);
  });

  it("hides a project's history until its button is pressed, with no empty note meanwhile", () => {
    const source = new Source();
    source.sessions = [...history, stoppedSession({ id: "shelf", archived: true })];
    const view = new ListView(source);
    expect(view.expanded.size).toBe(0);
    expect(view.order).toEqual([]);
    expect(view.visible.projects).toMatchObject([{ project: "acme-api", count: 0, history: 6, expanded: false }]);
    expect(view.emptyNote).toBeNull();
    view.toggle("acme-api");
    expect(view.visible.projects[0]!.expanded).toBe(true);
    expect(view.order).toHaveLength(6);
    view.toggle("acme-api");
    expect(view.order).toEqual([]);
  });

  it("shows a stopped session with a job record without its history", () => {
    const source = new Source();
    source.sessions = [...history, stoppedSession({ id: "bg", job: { id: "0c3f563e", state: "done", summary: null } })];
    const view = new ListView(source);
    expect(ids(view.order)).toEqual(["bg"]);
    expect(view.visible.projects[0]!.history).toBe(6);
  });

  it("shows every match while searching, history included", () => {
    const source = new Source();
    source.sessions = history;
    const view = new ListView(source);
    view.query = "old 3";
    expect(ids(view.order)).toEqual(["old3"]);
    expect(view.visible.projects[0]!.history).toBe(0);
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
    view.toggle("acme-api");
    expect(view.archived).toBe(0);
    expect(view.archiveToggle).toBeNull();
    source.sessions = history.map((s, i) => (i < 2 ? s : { ...s, archived: true }));
    expect(view.archived).toBe(4);
    expect(ids(view.order)).toEqual(["old0", "old1"]);
    expect(ids(view.listed)).toEqual(["old0", "old1"]);
    expect(view.archiveToggle).toBe("Archived (4)");
    view.toggleArchived();
    expect(view.showArchived).toBe(true);
    expect(view.order).toHaveLength(6);
    expect(view.listed).toHaveLength(6);
    view.toggle("acme-api");
    expect(ids(view.order)).toEqual(["old2", "old3", "old4", "old5"]);
    expect(view.visible.projects[0]).toMatchObject({ count: 0, history: 2 });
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
    expect(view.visible.projects).toEqual([]);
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
