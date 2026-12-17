/** The backend: commands and events of src-tauri/src/lib.rs, typed. */
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

/** Mirrors `Status` in crates/husk-core/src/model.rs, in display order. */
export const STATUSES = ["orphan", "disposable", "suspect", "portable", "shared", "associated", "ignored"] as const;
export type Status = (typeof STATUSES)[number];

/** Mirrors `Finding` in crates/husk-core/src/model.rs. */
export interface Finding {
  type: "folder" | "files";
  path: string;
  area: string;
  size: number;
  files: number;
  /** Unix seconds; 0 when unknown. */
  lastWrite: number;
  status: Status;
  match: string;
  source: "" | "dictionary" | "heuristic";
  kind: string;
  details: string;
}

export interface EnvIssue {
  scope: string;
  variable: string;
  entry: string;
  expanded: string;
  problem: string;
  details: string;
}

export interface Evidence {
  name: string;
  source: string;
  publisher: string;
  location: string;
}

export interface Entry {
  name: string;
  origin: string;
  category: string;
  shared: boolean;
  installed: boolean;
  detectedBy: string;
}

/** Mirrors `Report` in crates/husk-core/src/scanner/mod.rs. */
export interface Report {
  options: { days: number; minSize: number; all: boolean };
  started: number;
  durationMs: number;
  results: Finding[];
  envIssues: EnvIssue[];
  evidence: Evidence[];
  sources: { label: string; count: number }[];
  dictionary: { entries: Entry[]; loaded: string[]; errors: string[] };
  installed: number;
  apps: number;
  knownPaths: number;
}

/** Mirrors `Settings` in src-tauri/src/settings.rs. */
export interface Settings {
  days: number;
  minMb: number;
  all: boolean;
  reportDir: string | null;
  openReport: boolean;
  updates: boolean;
  /** `auto` (the system's), `light` or `dark`. */
  theme: string;
}

export interface ScanProgress {
  phase: string;
  done: number;
  total: number;
}

/** Mirrors `Files` in crates/husk-core/src/report/mod.rs. */
export interface Files {
  dir: string;
  html: string;
  csv: string;
  programs: string;
  env: string;
  suggestions: string;
  suggestN: number;
}

export interface AboutInfo {
  version: string;
  repository: string;
}

export interface UpdateInfo {
  version: string;
  notes: string | null;
}

export const onScanProgress = (handler: (p: ScanProgress) => void): Promise<UnlistenFn> =>
  listen<ScanProgress>("scan-progress", (e) => handler(e.payload));

/** A newer version found by the background check (src-tauri/src/updater.rs). */
export const onUpdateAvailable = (handler: (info: UpdateInfo) => void): Promise<UnlistenFn> =>
  listen<UpdateInfo>("update-available", (e) => handler(e.payload));

export const api = {
  settings: () => invoke<Settings>("get_settings"),
  setSettings: (settings: Settings) => invoke<Settings>("set_settings", { settings }),
  startScan: () => invoke<Report>("start_scan"),
  cancelScan: () => invoke<void>("cancel_scan"),
  exportReport: () => invoke<Files>("export_report"),
  openPath: (path: string) => invoke<void>("open_path", { path }),
  revealPath: (path: string) => invoke<void>("reveal_path", { path }),
  openConfigDir: () => invoke<string>("open_config_dir"),
  folders: () => invoke<{ config: string | null; defaultReports: string }>("folders"),
  pickFolder: (title: string, start?: string | null) => invoke<string | null>("pick_folder", { title, start }),
  aboutInfo: () => invoke<AboutInfo>("about_info"),
  openRepository: (page?: "new-program" | "contributing") => invoke<void>("open_repository", { page }),
  openLicenses: () => invoke<void>("open_licenses"),
  checkUpdate: () => invoke<UpdateInfo | null>("check_update"),
  installUpdate: () => invoke<void>("install_update"),
};
