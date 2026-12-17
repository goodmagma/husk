import { CircleCheck, Copy } from "lucide-react";
import type { Report } from "../api";
import { copyText } from "../ui";

/** The environment variables to review: PATH entries (missing folders, folders without programs,
 * entries inside orphan folders, duplicates), variables pointing to missing paths or orphan folders,
 * variables of programs that are not installed. */
export function EnvView(props: { report: Report; notify: (text: string) => void }) {
  const issues = props.report.envIssues;
  if (issues.length === 0) {
    return (
      <div className="center">
        <div className="empty-state">
          <div className="done-icon">
            <CircleCheck size={40} />
          </div>
          <h1>Environment looks clean</h1>
          <p className="lead">No variable points to a missing path or an orphan folder, or belongs to a program that is not installed.</p>
        </div>
      </div>
    );
  }
  return (
    <div className="page">
      <div className="page-head">
        <h2>Environment variables to review</h2>
        <p className="muted">
          PATH entries that are duplicated or point to missing folders, folders without executables or orphan
          folders; variables that point to missing paths or orphan folders; variables of programs that are not
          installed. Edit or remove them in the environment variables of the system.
        </p>
      </div>
      <div className="table-wrap boxed">
        <table className="grid static">
          <thead>
            <tr>
              <th>Variable</th>
              <th>Problem</th>
              <th>Value</th>
              <th>Details</th>
              <th />
            </tr>
          </thead>
          <tbody>
            {issues.map((i, n) => (
              <tr key={`${i.variable}-${i.scope}-${n}`}>
                <td className="nowrap">
                  {i.variable} <span className="small muted">{i.scope}</span>
                </td>
                <td className="nowrap">
                  <span className="tag s-orphan">{i.problem}</span>
                </td>
                <td className="path-cell">
                  <span className="path-text">{i.entry}</span>
                  {i.expanded && i.expanded !== i.entry && <span className="small muted">{i.expanded}</span>}
                </td>
                <td className="small">{i.details}</td>
                <td>
                  <button
                    className="ghost icon"
                    title="Copy the value"
                    aria-label="Copy the value"
                    onClick={() => copyText(i.entry).then((ok) => props.notify(ok ? "Value copied" : "Cannot copy"))}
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
