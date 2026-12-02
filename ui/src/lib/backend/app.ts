// App-level calls into the Rust side: the app version.
import { invoke } from "@tauri-apps/api/core";

/** The Pult version reported by the app (from `pult-core`). */
export function appVersion(): Promise<string> {
  return invoke<string>("app_version");
}
