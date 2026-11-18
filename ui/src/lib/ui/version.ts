// The version label shown in the sidebar footer, for each loading state.

export type VersionState =
  | { kind: "loading" }
  | { kind: "ready"; version: string }
  | { kind: "failed" };

export function versionLabel(state: VersionState): string {
  switch (state.kind) {
    case "loading":
      return "…";
    case "ready":
      return `v${state.version}`;
    case "failed":
      return "Version unavailable";
  }
}

/** The state once `get` (the app's version call) settles. */
export function loadVersion(get: () => Promise<string>): Promise<VersionState> {
  return get().then(
    (version) => ({ kind: "ready", version }),
    () => ({ kind: "failed" }),
  );
}
