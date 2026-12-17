import { useState } from "react";
import type { ScanProgress } from "../api";
import { int } from "../format";

const PHASES = ["Collecting installed programs", "Loading the dictionary", "Scanning folders", "Scanning files", "Checking environment variables"];

/** The scan running: its phases, the folders measured, and the button to stop it. */
export function Scanning(props: { progress: ScanProgress | null; onCancel: () => void }) {
  const [cancelling, setCancelling] = useState(false);
  const p = props.progress;
  const current = p ? PHASES.indexOf(p.phase) : 0;
  const share = p && p.total > 0 ? p.done / p.total : null;

  return (
    <div className="center">
      <div className="scan-card">
        <h2>Scanning…</h2>
        <ol className="phases">
          {PHASES.map((name, i) => (
            <li key={name} className={i < current ? "done" : i === current ? "now" : ""}>
              <span className="phase-dot" />
              {name}
              {i === current && share !== null && p && (
                <span className="muted small">
                  {" "}
                  · {int(p.done)} of {int(p.total)}
                </span>
              )}
            </li>
          ))}
        </ol>
        <div className={`bar ${share === null ? "moving" : ""}`}>
          <div style={share === null ? undefined : { width: `${Math.round(share * 100)}%` }} />
        </div>
        <div className="actions-row end">
          <button
            className="secondary"
            disabled={cancelling}
            onClick={() => {
              setCancelling(true);
              props.onCancel();
            }}
          >
            {cancelling ? "Stopping…" : "Cancel"}
          </button>
        </div>
      </div>
    </div>
  );
}
