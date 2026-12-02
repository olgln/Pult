// Tests for the notes under the launch options: a split error, warnings, and the last failure as an alert.
import { render, screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import StartNotes from "./StartNotes.svelte";
import { CHANNELS_WARNING } from "../../lib/sessions/new/warnings";

describe("StartNotes", () => {
  it("is empty when there is nothing to say", () => {
    const { container } = render(StartNotes, { split: { ok: true, args: [] }, warnings: [], message: null });
    expect(container.querySelector(".notes")!.textContent?.trim()).toBe("");
  });

  it("shows why the options cannot be split", () => {
    const { container } = render(StartNotes, {
      split: { ok: false, error: "A double quote is not closed." },
      warnings: [],
      message: null,
    });
    expect(container.querySelector(".notes")!.textContent?.trim()).toBe("A double quote is not closed.");
  });

  it("lists the warnings, then the failure as an alert", () => {
    const { container } = render(StartNotes, {
      split: { ok: true, args: ["--channels", "plugin:chat"] },
      warnings: [CHANNELS_WARNING],
      message: "The folder does not exist.",
    });
    const notes = [...container.querySelectorAll(".notes p")].map((p) => p.textContent);
    expect(notes).toEqual([CHANNELS_WARNING.text, "The folder does not exist."]);
    expect(screen.getByRole("alert").textContent).toBe("The folder does not exist.");
  });
});
