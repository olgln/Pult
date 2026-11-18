// App-level calls into the Rust side (terminal calls are in terminal/backend.ts), kept in one place so tests can mock them.
import { invoke } from "@tauri-apps/api/core";

/** The Pult version reported by the app (from `pult-core`). */
export function appVersion(): Promise<string> {
  return invoke<string>("app_version");
}
