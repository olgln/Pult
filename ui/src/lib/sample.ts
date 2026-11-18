// PLACEHOLDER DATA: a synthetic session list for the window shell, until the real list
// comes from pult-core. Every name here is made up. Replace `sampleSessions` at its one
// call site (App.svelte) with the real data source and delete this file.
import type { Session } from "./session";

const S = 1000;
const MIN = 60 * S;
const H = 60 * MIN;
const DAY = 24 * H;

/** A fixed set of sessions covering every status and place, with times relative to `now`. */
export function sampleSessions(now: number): Session[] {
  const base = { branch: "main", place: "pult", doing: null, error: null } as const;
  return [
    {
      ...base,
      id: "sample-1",
      title: "Raise the rate limit to 120",
      project: "acme-api",
      status: "needs_you",
      since: now - 4 * MIN,
    },
    {
      ...base,
      id: "sample-2",
      title: "Deploy the staging preview",
      project: "infra",
      status: "needs_you",
      since: now - 40 * S,
    },
    {
      ...base,
      id: "sample-3",
      title: "Speed up the search index",
      project: "acme-api",
      branch: "perf/search",
      status: "working",
      since: now - 12 * MIN,
      doing: { tool: "Bash", detail: "npm run build" },
    },
    {
      ...base,
      id: "sample-4",
      title: "Fix the flaky login test",
      project: "acme-api",
      status: "done",
      since: now - 2 * MIN,
    },
    {
      ...base,
      id: "sample-5",
      title: "Migrate the billing tables",
      project: "acme-api",
      status: "error",
      since: now - 1 * H,
      error: "server_error: the API returned an error. Try again.",
    },
    {
      ...base,
      id: "sample-6",
      title: "Audit the logging setup",
      project: "acme-api",
      status: "not_running",
      since: now - 1 * DAY - 2 * H,
    },
    {
      ...base,
      id: "sample-7",
      title: "Release notes bot",
      project: "docs-site",
      status: "idle",
      since: now - 25 * MIN,
      place: "external",
    },
    {
      ...base,
      id: "sample-8",
      title: "Review the style guide",
      project: "docs-site",
      branch: null,
      status: "not_running",
      since: now - 3 * DAY,
    },
    {
      ...base,
      id: "sample-9",
      title: "Cache module tests",
      project: "infra",
      status: "working",
      since: now - 3 * MIN,
      place: "terminal",
      doing: { tool: "Read", detail: "modules/cache/main.tf" },
    },
    {
      ...base,
      id: "sample-10",
      title: "Nightly dependency check",
      project: "infra",
      status: "idle",
      since: now - 2 * H,
      place: "background",
    },
  ];
}
