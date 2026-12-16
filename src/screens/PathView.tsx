import { CircleCheck, Copy } from "lucide-react";
import type { Report } from "../api";
import { copyText } from "../ui";

/** The PATH entries to review: missing folders, folders without programs, entries inside orphan
 * folders, duplicates. */
export function PathView(props: { report: Report; notify: (text: string) => void }) {
  const issues = props.report.pathIssues;
  if (issues.length === 0) {
    return (
      <div className="center">
        <div className="empty-state">
          <div className="done-icon">
            <CircleCheck size={40} />
          </div>
          <h1>PATH looks clean</h1>
          <p className="lead">No entry points to a missing folder, a folder without programs or an orphan folder.</p>
        </div>
      </div>
    );
  }
  return (
    <div className="page">
      <div className="page-head">
        <h2>PATH entries to review</h2>
        <p className="muted">
          Entries of the PATH variable that point to missing folders, folders without executables or orphan folders,
          and duplicated entries. Remove them in the environment variables of the system.
        </p>
      </div>
      <div className="table-wrap boxed">
        <table className="grid static">
          <thead>
            <tr>
              <th>Variable</th>
              <th>Problem</th>
              <th>Entry</th>
              <th>Details</th>
              <th />
            </tr>
          </thead>
          <tbody>
            {issues.map((i, n) => (
              <tr key={`${i.scope}-${n}`}>
                <td className="nowrap">PATH {i.scope}</td>
                <td className="nowrap">
                  <span className="tag s-orphan">{i.problem}</span>
                </td>
                <td className="path-cell">
                  <span className="path-text">{i.entry}</span>
                  {i.expanded !== i.entry && <span className="small muted">{i.expanded}</span>}
                </td>
                <td className="small">{i.details}</td>
                <td>
                  <button
                    className="ghost icon"
                    title="Copy the entry"
                    aria-label="Copy the entry"
                    onClick={() => copyText(i.entry).then((ok) => props.notify(ok ? "Entry copied" : "Cannot copy"))}
                  >
                    <Copy size={15} />
                  </button>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  );
}
