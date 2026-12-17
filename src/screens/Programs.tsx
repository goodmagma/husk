import { useMemo, useState } from "react";
import { Search } from "lucide-react";
import type { Report } from "../api";
import { int } from "../format";

type View = "dictionary" | "evidence";

/** What Husk knows about the installed programs: the dictionary entries it detected, and every
 * piece of evidence it collected (registry, menus, packages, processes, PATH, drivers). */
export function Programs(props: { report: Report }) {
  const { report } = props;
  const [view, setView] = useState<View>("dictionary");
  const [query, setQuery] = useState("");
  const [installedOnly, setInstalledOnly] = useState(false);
  const q = query.trim().toLowerCase();

  const entries = useMemo(
    () =>
      report.dictionary.entries
        .filter((e) => !e.shared && (!installedOnly || e.installed))
        .filter((e) => !q || e.name.toLowerCase().includes(q) || e.detectedBy.toLowerCase().includes(q))
        .sort((a, b) => a.name.toLowerCase().localeCompare(b.name.toLowerCase())),
    [report, q, installedOnly],
  );
  const evidence = useMemo(
    () =>
      report.evidence
        .filter((e) => !q || `${e.name} ${e.source} ${e.publisher} ${e.location}`.toLowerCase().includes(q))
        .sort((a, b) => a.source.localeCompare(b.source) || a.name.toLowerCase().localeCompare(b.name.toLowerCase())),
    [report, q],
  );

  return (
    <div className="page">
      <div className="page-head">
        <h2>Installed programs</h2>
        <p className="muted">
          What Husk knows about this computer. A folder of a dictionary entry is an orphan only when the entry is not
          detected as installed; a folder found by name is associated when it matches one of the installed programs.
          Use this page to see why a folder was, or was not, matched.
        </p>
      </div>
      <div className="toolbar flat">
        <div className="seg" role="tablist">
          <button className={view === "dictionary" ? "on" : ""} onClick={() => setView("dictionary")}>
            Dictionary ({int(report.apps)})
          </button>
          <button className={view === "evidence" ? "on" : ""} onClick={() => setView("evidence")}>
            Installed programs ({int(report.evidence.length)})
          </button>
        </div>
        <div className="search">
          <Search size={16} className="ic" />
          <input type="search" placeholder="Filter" value={query} onChange={(e) => setQuery(e.target.value)} />
        </div>
        {view === "dictionary" && (
          <label className="check inline">
            <input type="checkbox" checked={installedOnly} onChange={(e) => setInstalledOnly(e.target.checked)} />
            <span>Installed only</span>
          </label>
        )}
        <span className="spacer" />
        <span className="muted small">
          {view === "dictionary"
            ? `${report.installed} detected · ${report.dictionary.loaded.join(", ")}`
            : report.sources.map((s) => `${s.label} ${s.count}`).join(" · ")}
        </span>
      </div>
      <div className="table-wrap boxed">
        {view === "dictionary" ? (
          <table className="grid static">
            <thead>
              <tr>
                <th>Program</th>
                <th>Category</th>
                <th>Installed</th>
                <th>Detected by</th>
                <th>Origin</th>
              </tr>
            </thead>
            <tbody>
              {entries.map((e) => (
                <tr key={e.name}>
                  <td>{e.name}</td>
                  <td className="muted">{e.category}</td>
                  <td>{e.installed ? <span className="tag s-associated">yes</span> : <span className="muted">no</span>}</td>
                  <td className="small">{e.detectedBy}</td>
                  <td className="muted small">{e.origin}</td>
                </tr>
              ))}
            </tbody>
          </table>
        ) : (
          <table className="grid static">
            <thead>
              <tr>
                <th>Name</th>
                <th>Source</th>
                <th>Publisher</th>
                <th>Location</th>
              </tr>
            </thead>
            <tbody>
              {evidence.map((e, i) => (
                <tr key={i}>
                  <td>{e.name}</td>
                  <td className="muted small">{e.source}</td>
                  <td className="small">{e.publisher}</td>
                  <td className="small path-text">{e.location}</td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </div>
    </div>
  );
}
