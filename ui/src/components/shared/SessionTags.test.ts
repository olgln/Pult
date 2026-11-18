// Tests for the session tags: text, tooltip and the warning style.
import { render } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import SessionTags from "./SessionTags.svelte";
import { makeSession } from "../../testing/session";

describe("SessionTags", () => {
  it("renders nothing for a session Pult owns", () => {
    const { container } = render(SessionTags, { session: makeSession() });
    expect(container.querySelector(".tag")).toBeNull();
  });

  it("renders each tag with its tooltip, warnings marked", () => {
    const session = makeSession({ place: "external", conflict: true, pids: [1, 2] });
    const { container } = render(SessionTags, { session });
    const tags = [...container.querySelectorAll<HTMLElement>(".tag")];
    expect(tags.map((t) => t.textContent)).toEqual(["External", "2 processes"]);
    expect(tags.map((t) => t.classList.contains("warn"))).toEqual([false, true]);
    expect(tags[1]!.title).toContain("claude processes run this conversation");
  });
});
