// Tests for a session row: content, tag, archived, doing line, subagent count, job line, detail line, selection, waiting glow, click, ⌘-digit hint, the row's archive button.
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";
import SessionRow from "./SessionRow.svelte";
import type { Session } from "../../lib/sessions/model/session";
import { NOW, makeSession, stoppedSession } from "../../testing/session";

const MIN = 60_000;

interface Extra {
  digit?: number;
  hint?: boolean;
  ambiguous?: boolean;
}

function renderRow(overrides = {}, selected = false, extra: Extra = {}) {
  const onselect = vi.fn();
  const session = makeSession(overrides);
  render(SessionRow, { session, now: NOW, selected, onselect, ...extra });
  return { onselect, button: screen.getByRole("button") };
}

/** A row given an archive handler: the row button and the archive button, if any. */
function renderActionable(session: Session) {
  const onselect = vi.fn();
  const onarchive = vi.fn();
  render(SessionRow, { session, now: NOW, selected: false, onselect, onarchive });
  const [row, action = null] = screen.getAllByRole("button");
  return { onselect, onarchive, row: row!, action };
}

describe("SessionRow", () => {
  it("is a button with lamp, title and relative time", () => {
    const { button } = renderRow({ title: "Fix login", status: "done", since: NOW - 2 * MIN });
    expect(screen.getByRole("img", { name: "Done" })).toBeTruthy();
    expect(button.textContent).toContain("Fix login");
    const time = button.querySelector("time")!;
    expect(time.textContent).toBe("2 min");
    expect(time.getAttribute("datetime")).toBe(new Date(NOW - 2 * MIN).toISOString());
    expect(button.getAttribute("aria-current")).toBeNull();
    expect(button.querySelector(".tag")).toBeNull();
    expect(button.querySelector(".doing")).toBeNull();
    expect(button.querySelector(".subagents")).toBeNull();
  });

  it("calls onselect with its id", async () => {
    const { button, onselect } = renderRow({ id: "abc" });
    await fireEvent.click(button);
    expect(onselect).toHaveBeenCalledExactlyOnceWith("abc");
  });

  it("marks the selected row", () => {
    const { button } = renderRow({}, true);
    expect(button.getAttribute("aria-current")).toBe("true");
    expect(button.classList.contains("selected")).toBe(true);
  });

  it("shows what a working session is doing", () => {
    const { button } = renderRow({
      status: "working",
      doing: { tool: "Bash", detail: "npm run build" },
    });
    expect(button.querySelector(".doing")!.textContent).toBe("Bash: npm run build");
  });

  it("shows the working subagents on their own line, below the doing line", () => {
    const { button } = renderRow({
      status: "working",
      doing: { tool: "Task", detail: "review the parser" },
      subagents: 2,
    });
    const lines = [...button.querySelectorAll(".doing, .subagents")].map((e) => e.textContent);
    expect(lines).toEqual(["Task: review the parser", "2 subagents working"]);
  });

  it("shows a single working subagent without a doing line", () => {
    const { button } = renderRow({ status: "working", subagents: 1 });
    expect(button.querySelector(".doing")).toBeNull();
    expect(button.querySelector(".subagents")!.textContent).toBe("1 subagent working");
  });

  it("shows the tag of a session Pult does not own", () => {
    const { button } = renderRow({ place: "external" });
    expect(button.querySelector(".tag")!.textContent).toBe("External");
  });

  it("lets a waiting lamp glow with the waiting time", () => {
    const { button } = renderRow({ status: "needs_you", since: NOW - 5 * MIN });
    expect(button.classList.contains("waiting")).toBe(true);
    const lamp = screen.getByRole("img", { name: "Needs you" });
    expect(lamp.style.getPropertyValue("--glow")).toBe("0.5");
  });

  it("dims a session that is not running", () => {
    render(SessionRow, { session: stoppedSession(), now: NOW, selected: false, onselect: vi.fn() });
    const button = screen.getByRole("button");
    expect(button.classList.contains("off")).toBe(true);
    expect(button.classList.contains("unknown")).toBe(false);
    expect(button.classList.contains("archived")).toBe(false);
  });

  it("dims an archived session further and tags it", () => {
    const { button } = renderRow({ archived: true });
    expect(button.classList.contains("archived")).toBe(true);
    expect(button.querySelector(".tag")!.textContent).toBe("Archived");
  });

  it("shows a session of unknown liveness as neither running nor stopped", () => {
    const { button } = renderRow({ status: "needs_you", liveness: "unknown", place: null });
    expect(button.classList.contains("unknown")).toBe(true);
    expect(button.classList.contains("off")).toBe(false);
    expect(button.classList.contains("waiting")).toBe(false);
    expect(screen.getByRole("img", { name: "Status unknown" })).toBeTruthy();
    const tag = button.querySelector<HTMLElement>(".tag")!;
    expect(tag.textContent).toBe("Unknown");
    expect(tag.title).toBe("Pult could not tell whether this session is running");
  });

  it("warns when two processes run the conversation", () => {
    const { button } = renderRow({ conflict: true, pids: [10, 11] });
    expect(button.querySelector(".tag.warn")!.textContent).toBe("2 processes");
  });

  it("puts the error text in the lamp tooltip", () => {
    renderRow({ status: "error", error: "rate_limit" });
    expect(screen.getByRole("img", { name: "Error" }).getAttribute("title")).toBe(
      "Error: rate_limit",
    );
  });

  it("has no shortcut without a digit", () => {
    const { button } = renderRow();
    expect(button.hasAttribute("aria-keyshortcuts")).toBe(false);
    expect(button.querySelector("kbd")).toBeNull();
  });

  it("names its ⌘-digit and shows it in place of the time only as a hint", () => {
    const { button } = renderRow({}, false, { digit: 3 });
    expect(button.getAttribute("aria-keyshortcuts")).toBe("Meta+3");
    const kbd = button.querySelector("kbd")!;
    expect(kbd.textContent).toBe("⌘3");
    // Both stay in one cell; the class decides which one is visible.
    expect(kbd.parentElement!.classList.contains("hint")).toBe(false);
    expect(kbd.parentElement).toBe(button.querySelector("time")!.parentElement);
  });

  it("marks the hint as shown while hinting", () => {
    const { button } = renderRow({}, false, { digit: 1, hint: true });
    expect(button.querySelector(".when")!.classList.contains("hint")).toBe(true);
  });

  it("ignores the hint flag without a digit", () => {
    const { button } = renderRow({}, false, { hint: true });
    expect(button.querySelector(".when")!.classList.contains("hint")).toBe(false);
  });

  describe("detail line", () => {
    const detail = "Make the login form remember the user";

    it("shows the detail of a same-titled session", () => {
      const { button } = renderRow({ detail }, false, { ambiguous: true });
      expect(button.querySelector(".detail")!.textContent).toBe(detail);
      // Appended to the row's name, after the time.
      const name = `Idle Sample session 0 s ${detail}`;
      expect(screen.getByRole("button", { name })).toBe(button);
    });

    it("leaves it out while the title is unique or there is no detail", () => {
      expect(renderRow({ detail }).button.querySelector(".detail")).toBeNull();
      cleanup();
      const { button } = renderRow({}, false, { ambiguous: true });
      expect(button.querySelector(".detail")).toBeNull();
    });

    it("gives way to the doing line", () => {
      const doing = { tool: "Bash", detail: "npm test" };
      renderRow({ detail, status: "working", doing }, false, { ambiguous: true });
      expect(document.querySelector(".detail")).toBeNull();
      expect(document.querySelector(".doing")).not.toBeNull();
    });

    it("sits above the subagent count without a doing line", () => {
      const { button } = renderRow({ detail, status: "working", subagents: 2 }, false, {
        ambiguous: true,
      });
      const lines = [...button.querySelectorAll(".detail, .subagents")].map((e) => e.textContent);
      expect(lines).toEqual([detail, "2 subagents working"]);
    });
  });

  describe("job line", () => {
    const job = { id: "0c3f563e", state: "blocked", summary: "Which database to migrate?" } as const;

    it("shows the job's state and summary, appended to the row's name", () => {
      const { button } = renderRow({ job });
      expect(button.querySelector(".job")!.textContent).toBe("Needs input · Which database to migrate?");
      const name = "Idle Sample session 0 s Needs input · Which database to migrate?";
      expect(screen.getByRole("button", { name })).toBe(button);
    });

    it("leaves it out without a summary, so the detail line shows", () => {
      const { button } = renderRow(
        { job: { id: "0c3f563e", state: "done", summary: null }, detail: "First prompt" },
        false,
        { ambiguous: true },
      );
      expect(button.querySelector(".job")).toBeNull();
      expect(button.querySelector(".detail")!.textContent).toBe("First prompt");
    });

    it("comes after the doing line and before the detail line", () => {
      const doing = { tool: "Bash", detail: "npm test" };
      renderRow({ job, doing, status: "working" });
      expect(document.querySelector(".job")).toBeNull();
      expect(document.querySelector(".doing")).not.toBeNull();
      cleanup();
      const { button } = renderRow({ job, detail: "First prompt" }, false, { ambiguous: true });
      expect(button.querySelector(".detail")).toBeNull();
      expect(button.querySelector(".job")).not.toBeNull();
    });
  });

  describe("archive button", () => {
    it("archives a stopped session without selecting it, named after the row's title", async () => {
      const { row, action, onarchive, onselect } = renderActionable(
        stoppedSession({ id: "old", title: "Old work" }),
      );
      expect(action!.textContent).toBe("Archive");
      expect(row.contains(action)).toBe(false);
      expect(row.parentElement!.classList.contains("actionable")).toBe(true);
      const described = document.getElementById(action!.getAttribute("aria-describedby")!)!;
      expect(described.textContent).toBe("Old work");
      expect(row.contains(described)).toBe(true);
      await fireEvent.click(action!);
      expect(onarchive).toHaveBeenCalledExactlyOnceWith("old");
      expect(onselect).not.toHaveBeenCalled();
    });

    it("unarchives an archived session", async () => {
      const { action, onarchive } = renderActionable(stoppedSession({ id: "x", archived: true }));
      expect(action!.textContent).toBe("Unarchive");
      await fireEvent.click(action!);
      expect(onarchive).toHaveBeenCalledExactlyOnceWith("x");
    });

    it("is left out while the session runs or its liveness is unknown", () => {
      expect(renderActionable(makeSession({ id: "a" })).action).toBeNull();
      cleanup();
      const unknown = makeSession({ id: "b", liveness: "unknown", place: null });
      const { row, action } = renderActionable(unknown);
      expect(action).toBeNull();
      expect(row.parentElement!.classList.contains("actionable")).toBe(false);
    });

    it("is left out without a handler", () => {
      render(SessionRow, { session: stoppedSession(), now: NOW, selected: false, onselect: vi.fn() });
      expect(screen.getAllByRole("button")).toHaveLength(1);
    });
  });
});
