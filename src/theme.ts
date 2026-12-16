/**
 * The light and dark look of the window. The theme in the settings (`auto`, `light` or `dark`)
 * becomes `data-theme="light|dark"` on <html>, which picks the colours in styles.css; `auto`
 * follows the system, also when it changes while the app is open. The title bar follows
 * `apply_theme` in src-tauri/src/lib.rs.
 */
import { invoke } from "@tauri-apps/api/core";
import type { Settings } from "./api";

export type Theme = "auto" | "light" | "dark";

const systemDark = window.matchMedia("(prefers-color-scheme: dark)");
let chosen: Theme = "auto";

function paint() {
  const dark = chosen === "dark" || (chosen === "auto" && systemDark.matches);
  document.documentElement.dataset.theme = dark ? "dark" : "light";
}

systemDark.addEventListener("change", () => {
  if (chosen === "auto") paint();
});

/** Shows the window in `theme` at once; anything unknown is `auto`. */
export function applyTheme(theme: string) {
  chosen = theme === "light" || theme === "dark" ? theme : "auto";
  paint();
}

/** Applies the saved theme; call before the first render. */
export async function initTheme(): Promise<void> {
  try {
    applyTheme((await invoke<Settings>("get_settings")).theme);
  } catch {
    applyTheme("auto");
  }
}
