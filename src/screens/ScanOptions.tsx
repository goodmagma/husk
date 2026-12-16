import type { Settings } from "../api";

const MIN_SIZES = [
  { mb: 0, label: "All sizes" },
  { mb: 1, label: "1 MB" },
  { mb: 10, label: "10 MB" },
  { mb: 100, label: "100 MB" },
];

/** The options of a scan, on the first screen and in the settings. */
export function ScanOptions(props: { value: Settings; onChange: (s: Settings) => void }) {
  const { value: s, onChange } = props;
  return (
    <div className="scan-options">
      <div className="opt-row">
        <label htmlFor="opt-days">
          Orphan after
          <small>Days without changes before a folder with no program counts as a leftover.</small>
        </label>
        <div className="with-unit">
          <input
            id="opt-days"
            className="field num-field"
            type="number"
            min={1}
            value={Number.isNaN(s.days) ? "" : s.days}
            onChange={(e) => onChange({ ...s, days: e.target.valueAsNumber })}
          />
          <span className="muted">days</span>
        </div>
      </div>
      <div className="opt-row">
        <label htmlFor="opt-min">
          Minimum size
          <small>Folders guessed from their name are listed from this size; known ones always are.</small>
        </label>
        <select
          id="opt-min"
          className="field"
          value={s.minMb}
          onChange={(e) => onChange({ ...s, minMb: Number(e.target.value) })}
        >
          {MIN_SIZES.map((m) => (
            <option key={m.mb} value={m.mb}>
              {m.label}
            </option>
          ))}
          {!MIN_SIZES.some((m) => m.mb === s.minMb) && <option value={s.minMb}>{s.minMb} MB</option>}
        </select>
      </div>
      <label className="check">
        <input type="checkbox" checked={s.all} onChange={(e) => onChange({ ...s, all: e.target.checked })} />
        <span>
          Include system folders
          <small>Also list the folders of Windows, macOS or the desktop, marked as system.</small>
        </span>
      </label>
    </div>
  );
}
