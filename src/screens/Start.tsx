import { useState } from "react";
import { CircleAlert, FolderSearch, Search, ShieldCheck } from "lucide-react";
import type { Settings } from "../api";
import { Logo } from "../ui";
import { ScanOptions } from "./ScanOptions";

/** The first screen: what Husk does, the options of the scan and the button to start it. */
export function Start(props: { settings: Settings; error: string | null; onScan: (settings: Settings) => void }) {
  const [draft, setDraft] = useState<Settings>(props.settings);
  const valid = Number.isInteger(draft.days) && draft.days >= 1;

  return (
    <div className="center start">
      <div className="hero">
        <Logo size={72} />
        <h1>Find what uninstalled programs left behind</h1>
        <p className="lead">
          Husk looks through program, data and profile folders and lists the folders and files that no installed
          program uses anymore. It only reads: nothing is ever deleted.
        </p>
      </div>
      <div className="start-card">
        <ScanOptions value={draft} onChange={setDraft} />
        {props.error && (
          <div className="error-box" role="alert">
            <CircleAlert size={18} className="ic" />
            <div>
              <b>The scan failed.</b>
              <div className="small">{props.error}</div>
            </div>
          </div>
        )}
        <button className="big" disabled={!valid} onClick={() => props.onScan(draft)}>
          <Search size={18} />
          Start scan
        </button>
      </div>
      <div className="footnote">
        <span>
          <ShieldCheck size={16} /> Read-only: you decide what to delete
        </span>
        <span>
          <FolderSearch size={16} /> A dictionary of known programs, plus your own entries
        </span>
      </div>
    </div>
  );
}
