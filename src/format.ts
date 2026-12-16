/** Sizes, dates and labels, as in the reports of crates/husk-core/src/report. */
import type { Status } from "./api";

export function bytes(b: number): string {
  const units = ["B", "KB", "MB", "GB", "TB"];
  let v = b;
  for (let i = 0; i < units.length; i++) {
    if (v < 1024 || i === units.length - 1) return i === 0 ? `${b} B` : `${v.toFixed(1)} ${units[i]}`;
    v /= 1024;
  }
  return "";
}

export function date(ts: number): string {
  if (!ts) return "-";
  const d = new Date(ts * 1000);
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

export function dateTime(ts: number): string {
  const d = new Date(ts * 1000);
  return `${date(ts)} ${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
}

export const int = (n: number) => n.toLocaleString("en-US");

export const plural = (n: number, one: string, many: string) => `${int(n)} ${n === 1 ? one : many}`;

/** Mirrors `Status::label` and `Status::title` in crates/husk-core/src/model.rs. */
export const STATUS_LABEL: Record<Status, string> = {
  orphan: "Likely orphan",
  disposable: "Disposable files",
  suspect: "Recently used",
  portable: "Portable program",
  shared: "Shared folder",
  associated: "Belongs to a program",
  ignored: "System / ignored",
};

export const STATUS_TITLE: Record<Status, string> = {
  orphan: "Likely orphans",
  disposable: "Disposable",
  suspect: "Recently used",
  portable: "Portable",
  shared: "Shared",
  associated: "Associated",
  ignored: "System",
};

/** One word per status, for the tags in the tables. */
export const STATUS_SHORT: Record<Status, string> = {
  orphan: "Orphan",
  disposable: "Disposable",
  suspect: "Recent",
  portable: "Portable",
  shared: "Shared",
  associated: "Associated",
  ignored: "System",
};

export const STATUS_HINT: Record<Status, string> = {
  orphan: "No installed program uses it: a leftover of an uninstalled program.",
  disposable: "Logs and crash dumps: they can be deleted even while the program is installed.",
  suspect: "No program found, but it was changed recently: check what uses it before deleting.",
  portable: "It contains executables: maybe a program unzipped here rather than installed.",
  shared: "Used by several programs (caches, models, tools): delete only if none of them needs it.",
  associated: "It belongs to a program that is still installed.",
  ignored: "A folder of the system, never listed as a leftover.",
};

/** Mirrors `kind_label` in crates/husk-core/src/model.rs. */
export function kindLabel(kind: string): string {
  const labels: Record<string, string> = {
    models: "Models",
    cache: "Cache",
    config: "Configuration",
    data: "User data",
    app: "Program",
    logs: "Logs",
    dump: "Crash dump",
  };
  return labels[kind] ?? kind;
}
