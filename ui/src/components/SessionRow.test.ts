// Tests for a session row: content, tag, doing line, selection, waiting glow, click.
import { fireEvent, render, screen } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";
import SessionRow from "./SessionRow.svelte";
import { NOW, makeSession } from "../testing/session";

const MIN = 60_000;

function renderRow(overrides = {}, selected = false) {
  const onselect = vi.fn();
  const session = makeSession(overrides);
  render(SessionRow, { session, now: NOW, selected, onselect });
  return { onselect, button: screen.getByRole("button") };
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
    renderRow({ status: "not_running" });
    expect(screen.getByRole("button").classList.contains("off")).toBe(true);
  });

  it("puts the error text in the lamp tooltip", () => {
    renderRow({ status: "error", error: "rate_limit" });
    expect(screen.getByRole("img", { name: "Error" }).getAttribute("title")).toBe(
      "Error: rate_limit",
    );
  });
});
