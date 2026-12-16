import { useEffect, useState } from "react";
import { FolderCog, FolderOpen, Monitor, Moon, Sun } from "lucide-react";
import { api, type Settings } from "../api";
import { applyTheme, type Theme } from "../theme";
import { Dialog } from "../ui";
import { ScanOptions } from "./ScanOptions";

const THEMES: { value: Theme; label: string; icon: typeof Sun }[] = [
  { value: "auto", label: "System", icon: Monitor },
  { value: "light", label: "Light", icon: Sun },
  { value: "dark", label: "Dark", icon: Moon },
];

/** "Settings": look, the scan, the report folder, updates and the personal dictionary. */
export function SettingsDialog(props: {
  settings: Settings;
  onSave: (settings: Settings) => void;
  notify: (text: string) => void;
  onClose: () => void;
}) {
  const { settings, onSave, notify } = props;
  const [draft, setDraft] = useState(settings);
  const [folders, setFolders] = useState<{ config: string | null; defaultReports: string } | null>(null);

  useEffect(() => {
    api.folders().then(setFolders, () => {});
  }, []);

  const save = (next: Settings) => {
    setDraft(next);
    if (Number.isInteger(next.days) && next.days >= 1) onSave(next);
  };

  const setTheme = (theme: Theme) => {
    applyTheme(theme);
    save({ ...draft, theme });
  };

  const pickReports = () =>
    api
      .pickFolder("Folder for the reports", draft.reportDir ?? folders?.defaultReports)
      .then((dir) => dir && save({ ...draft, reportDir: dir }), (e) => notify(String(e)));

  return (
    <Dialog onClose={props.onClose}>
      <div className="settings">
        <h2>Settings</h2>

        <div className="set-row">
          <span id="set-theme">Appearance</span>
          <div className="seg" role="radiogroup" aria-labelledby="set-theme">
            {THEMES.map(({ value, label, icon: Icon }) => (
              <button
                key={value}
                role="radio"
                aria-checked={draft.theme === value}
                className={draft.theme === value ? "on" : ""}
                onClick={() => setTheme(value)}
              >
                <Icon size={15} />
                {label}
              </button>
            ))}
          </div>
        </div>

        <h3>Scan</h3>
        <ScanOptions value={draft} onChange={save} />

        <h3>Reports</h3>
        <div className="set-row">
          <span className="set-path" title={draft.reportDir ?? folders?.defaultReports}>
            {draft.reportDir ?? `${folders?.defaultReports ?? "…"} (temporary folder)`}
          </span>
          <span className="set-buttons">
            {draft.reportDir && (
              <button className="ghost small" onClick={() => save({ ...draft, reportDir: null })}>
                Reset
              </button>
            )}
            <button className="secondary small" onClick={pickReports}>
              <FolderOpen size={14} />
              Change
            </button>
          </span>
        </div>
        <p className="set-hint">Each export writes a husk_&lt;date&gt;_&lt;time&gt; folder with an HTML page and CSV tables.</p>
        <label className="check">
          <input type="checkbox" checked={draft.openReport} onChange={(e) => save({ ...draft, openReport: e.target.checked })} />
          <span>Open the HTML report after exporting it</span>
        </label>

        <h3>Personal dictionary</h3>
        <div className="set-row">
          <span className="set-path" title={folders?.config ?? ""}>
            {folders?.config ?? "…"}
          </span>
          <button className="secondary small" onClick={() => api.openConfigDir().catch((e) => notify(String(e)))}>
            <FolderCog size={14} />
            Open
          </button>
        </div>
        <p className="set-hint">
          Put apps.user.toml (your own entries) and ignore.txt (folders to skip) here. They apply at the next scan.
        </p>

        <label className="check">
          <input type="checkbox" checked={draft.updates} onChange={(e) => save({ ...draft, updates: e.target.checked })} />
          <span>
            Check for updates automatically
            <small>At start and every few hours. Only the list of releases is downloaded from GitHub.</small>
          </span>
        </label>

        <div className="actions-row end">
          <button className="ghost" onClick={props.onClose}>
            Close
          </button>
        </div>
      </div>
    </Dialog>
  );
}
