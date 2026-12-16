import { useMemo, useState } from "react";
import { ArrowDown, ArrowUp, CircleAlert, ExternalLink, FileText, Folder, FolderOpen, Search, TriangleAlert } from "lucide-react";
import { STATUSES, api, type Files, type Finding, type Report, type Status } from "../api";
import { STATUS_HINT, STATUS_SHORT, STATUS_TITLE, bytes, date, dateTime, int, kindLabel, plural } from "../format";
import { PathText } from "../ui";
import { Detail } from "./Detail";

/** The statuses shown at first: the ones worth a look. */
const DEFAULT_ON: Status[] = ["orphan", "disposable", "suspect", "portable", "shared"];

const MIN_SIZES = [
  { bytes: 0, label: "Any size" },
  { bytes: 1 << 20, label: "≥ 1 MB" },
  { bytes: 10 << 20, label: "≥ 10 MB" },
  { bytes: 100 << 20, label: "≥ 100 MB" },
  { bytes: 1 << 30, label: "≥ 1 GB" },
];

type SortKey = "status" | "path" | "kind" | "size" | "files" | "lastWrite" | "source";

const COLUMNS: { key: SortKey; label: string; num?: boolean }[] = [
  { key: "status", label: "Status" },
  { key: "path", label: "Path" },
  { key: "kind", label: "Content" },
  { key: "size", label: "Size", num: true },
  { key: "files", label: "Files", num: true },
  { key: "lastWrite", label: "Modified" },
  { key: "source", label: "Found by" },
];

const statusOrder = (s: Status) => STATUSES.indexOf(s);

/** The folders and files of the scan: a summary by status, filters, the table and the detail of
 * the selected row. */
export function Findings(props: { report: Report; files: Files | null; notify: (text: string) => void }) {
  const { report } = props;
  const [shown, setShown] = useState<Set<Status>>(() => new Set(DEFAULT_ON));
  const [query, setQuery] = useState("");
  const [minSize, setMinSize] = useState(0);
  const [sort, setSort] = useState<{ key: SortKey; desc: boolean }>({ key: "status", desc: false });
  const [selected, setSelected] = useState<Finding | null>(null);

  const totals = useMemo(() => {
    const t = new Map<Status, { n: number; size: number }>();
    for (const s of STATUSES) t.set(s, { n: 0, size: 0 });
    for (const r of report.results) {
      const v = t.get(r.status)!;
      v.n++;
      v.size += r.size;
    }
    return t;
  }, [report]);

  const rows = useMemo(() => {
    const q = query.trim().toLowerCase();
    const list = report.results.filter(
      (r) =>
        shown.has(r.status) &&
        r.size >= minSize &&
        (!q || r.path.toLowerCase().includes(q) || r.match.toLowerCase().includes(q) || r.details.toLowerCase().includes(q)),
    );
    const dir = sort.desc ? -1 : 1;
    const cmp = (a: Finding, b: Finding): number => {
      switch (sort.key) {
        case "status":
          return statusOrder(a.status) - statusOrder(b.status) || b.size - a.size;
        case "path":
          return a.path.localeCompare(b.path);
        case "kind":
          return kindLabel(a.kind).localeCompare(kindLabel(b.kind));
        case "source":
          return a.source.localeCompare(b.source);
        default:
          return a[sort.key] - b[sort.key];
      }
    };
    return list.sort((a, b) => dir * cmp(a, b));
  }, [report, shown, query, minSize, sort]);

  const toggle = (s: Status) =>
    setShown((prev) => {
      const next = new Set(prev);
      if (next.has(s)) next.delete(s);
      else next.add(s);
      return next;
    });

  const sortBy = (key: SortKey) =>
    setSort((s) => (s.key === key ? { key, desc: !s.desc } : { key, desc: key === "size" || key === "files" || key === "lastWrite" }));

  const reclaim = (totals.get("orphan")?.size ?? 0) + (totals.get("disposable")?.size ?? 0);
  const leftovers = (totals.get("orphan")?.n ?? 0) + (totals.get("disposable")?.n ?? 0);
  const visibleStatuses = STATUSES.filter((s) => s !== "ignored" || report.options.all);
  const errors = report.dictionary.errors;

  return (
    <div className="findings">
      <section className="summary">
        <div className="headline">
          <div className="big-number">{bytes(reclaim)}</div>
          <div className="muted">
            in {plural(leftovers, "likely leftover", "likely leftovers")} · scanned {dateTime(report.started)} in{" "}
            {(report.durationMs / 1000).toFixed(1)} s · {report.installed} of {report.apps} known programs installed
          </div>
        </div>
        <div className="status-cards">
          {visibleStatuses.map((s) => {
            const t = totals.get(s)!;
            return (
              <button
                key={s}
                className={`status-card s-${s} ${shown.has(s) ? "on" : ""}`}
                aria-pressed={shown.has(s)}
                title={STATUS_HINT[s]}
                onClick={() => toggle(s)}
              >
                <span className="sc-title">
                  <span className="sc-dot" />
                  {STATUS_TITLE[s]}
                </span>
                <span className="sc-n">{int(t.n)}</span>
                <span className="sc-size">{bytes(t.size)}</span>
              </button>
            );
          })}
        </div>
        {errors.length > 0 && (
          <div className="alert">
            <TriangleAlert size={18} className="ic" />
            <div>
              <b>Some dictionary entries could not be read.</b>
              {errors.map((e) => (
                <div key={e} className="small">
                  {e}
                </div>
              ))}
            </div>
          </div>
        )}
      </section>
      <div className="toolbar">
        <div className="search">
          <Search size={16} className="ic" />
          <input
            type="search"
            placeholder="Filter by path, program or note"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
          />
        </div>
        <select className="field" value={minSize} onChange={(e) => setMinSize(Number(e.target.value))}>
          {MIN_SIZES.map((m) => (
            <option key={m.bytes} value={m.bytes}>
              {m.label}
            </option>
          ))}
        </select>
        <span className="spacer" />
        {props.files && (
          <span className="exported">
            <button className="ghost small" onClick={() => api.openPath(props.files!.html).catch((e) => props.notify(String(e)))}>
              <ExternalLink size={14} />
              Open report
            </button>
            <button className="ghost small" onClick={() => api.openPath(props.files!.dir).catch((e) => props.notify(String(e)))}>
              <FolderOpen size={14} />
              Report folder
            </button>
          </span>
        )}
        <span className="muted small">
          {plural(rows.length, "row", "rows")} · {bytes(rows.reduce((n, r) => n + r.size, 0))}
        </span>
      </div>
      <div className="split">
        <div className="table-wrap">
          {rows.length === 0 ? (
            <div className="empty">
              <CircleAlert size={22} />
              <p>Nothing matches the filters.</p>
            </div>
          ) : (
            <table className="grid">
              <thead>
                <tr>
                  {COLUMNS.map((c) => (
                    <th key={c.key} className={c.num ? "num" : ""} onClick={() => sortBy(c.key)} aria-sort={sort.key === c.key ? (sort.desc ? "descending" : "ascending") : "none"}>
                      {c.label}
                      {sort.key === c.key && (sort.desc ? <ArrowDown size={13} /> : <ArrowUp size={13} />)}
                    </th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {rows.map((r) => (
                  <tr
                    key={r.path}
                    className={selected?.path === r.path ? "sel" : ""}
                    onClick={() => setSelected(r)}
                  >
                    <td>
                      <span className={`tag s-${r.status}`}>{STATUS_SHORT[r.status]}</span>
                    </td>
                    <td className="path-cell">
                      <span className="path-line">
                        {r.type === "files" ? <FileText size={14} className="ic muted" /> : <Folder size={14} className="ic muted" />}
                        <span className="path-text"><PathText path={r.path} /></span>
                      </span>
                      <span className="small muted">
                        {r.area}
                        {r.match && ` · ${r.match}`}
                      </span>
                    </td>
                    <td className={r.kind === "data" ? "warn-text" : ""}>{kindLabel(r.kind)}</td>
                    <td className="num">{bytes(r.size)}</td>
                    <td className="num">{int(r.files)}</td>
                    <td className="nowrap">{date(r.lastWrite)}</td>
                    <td className="muted">{r.source}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </div>
        {selected && <Detail finding={selected} notify={props.notify} onClose={() => setSelected(null)} />}
      </div>
    </div>
  );
}
