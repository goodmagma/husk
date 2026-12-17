import { useEffect, useState } from "react";
import { Download, FileDown, Info, ListChecks, Route, Package, RotateCw, Settings as Gear } from "lucide-react";
import { api, onScanProgress, onUpdateAvailable, type Files, type Report, type ScanProgress, type Settings, type UpdateInfo } from "./api";
import { AboutDialog } from "./screens/About";
import { Findings } from "./screens/Findings";
import { EnvView } from "./screens/EnvView";
import { Programs } from "./screens/Programs";
import { Scanning } from "./screens/Scanning";
import { SettingsDialog } from "./screens/Settings";
import { Start } from "./screens/Start";
import { Logo, useToast } from "./ui";

type Tab = "findings" | "env" | "programs";

export function App() {
  const [settings, setSettings] = useState<Settings | null>(null);
  const [scanning, setScanning] = useState(false);
  const [progress, setProgress] = useState<ScanProgress | null>(null);
  const [report, setReport] = useState<Report | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [tab, setTab] = useState<Tab>("findings");
  const [files, setFiles] = useState<Files | null>(null);
  const [exporting, setExporting] = useState(false);
  // Updates (src-tauri/src/updater.rs): a newer version found, and the About dialog.
  const [update, setUpdate] = useState<UpdateInfo | null>(null);
  const [about, setAbout] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [toast, showToast] = useToast();

  useEffect(() => {
    api.settings().then(setSettings, (e) => showToast(String(e)));
  }, [showToast]);

  useEffect(() => {
    let gone = false;
    const offs: (() => void)[] = [];
    const keep = (p: Promise<() => void>) => p.then((u) => (gone ? u() : offs.push(u)));
    keep(onScanProgress(setProgress));
    keep(onUpdateAvailable(setUpdate));
    return () => {
      gone = true;
      offs.forEach((u) => u());
    };
  }, []);

  const saveSettings = (next: Settings) =>
    api.setSettings(next).then(
      (s) => {
        setSettings(s);
        return s;
      },
      (e) => {
        showToast(`Cannot save the settings: ${e}`);
        throw e;
      },
    );

  const scan = async (next?: Settings) => {
    if (next) {
      try {
        await saveSettings(next);
      } catch {
        return;
      }
    }
    setError(null);
    setProgress(null);
    setScanning(true);
    try {
      const r = await api.startScan();
      setReport(r);
      setFiles(null);
      setTab("findings");
    } catch (e) {
      if (String(e) !== "cancelled") setError(String(e));
    } finally {
      setScanning(false);
    }
  };

  const exportReport = () => {
    setExporting(true);
    api
      .exportReport()
      .then(
        (f) => {
          setFiles(f);
          showToast(`Report saved in ${f.dir}`);
        },
        (e) => showToast(`Cannot write the report: ${e}`),
      )
      .finally(() => setExporting(false));
  };

  const installUpdate = () => {
    showToast("Downloading the update…");
    api.installUpdate().catch((e) => showToast(`The update failed: ${e}`));
  };

  const setUpdates = (on: boolean) => {
    if (settings) saveSettings({ ...settings, updates: on }).catch(() => {});
  };

  const showResults = report && !scanning;
  const orphans = report ? report.results.filter((r) => r.status === "orphan").length : 0;
  return (
    <div className="app">
      <header className="topbar">
        <div className="brand">
          <Logo />
          <span>Husk</span>
        </div>
        {showResults && (
          <nav className="tabs">
            <button className={tab === "findings" ? "on" : ""} onClick={() => setTab("findings")}>
              <ListChecks size={16} />
              Findings
              {orphans > 0 && (
                <span className="count-badge" title="Likely orphans">
                  {orphans}
                </span>
              )}
            </button>
            <button className={tab === "env" ? "on" : ""} onClick={() => setTab("env")}>
              <Route size={16} />
              Environment
              {report.envIssues.length > 0 && <span className="count-badge">{report.envIssues.length}</span>}
            </button>
          </nav>
        )}
        <span className="spacer" />
        {showResults && (
          <>
            <button className="secondary" onClick={exportReport} disabled={exporting} title="Write the HTML and CSV report files">
              <FileDown size={16} />
              Export report
            </button>
            <button onClick={() => scan()} title="Scan again with the same options">
              <RotateCw size={16} />
              Scan again
            </button>
          </>
        )}
        {update && !scanning && (
          <button className="update-chip" title={`Version ${update.version} is available`} onClick={installUpdate}>
            <Download size={16} />
            Update
          </button>
        )}
        {showResults && (
          <button
            className={`ghost icon${tab === "programs" ? " on" : ""}`}
            title="Installed programs: what Husk detected and why"
            aria-label="Installed programs"
            onClick={() => setTab(tab === "programs" ? "findings" : "programs")}
          >
            <Package size={18} />
          </button>
        )}
        <button
          className="ghost icon"
          title="Settings"
          aria-label="Settings"
          disabled={!settings}
          onClick={() => setSettingsOpen(true)}
        >
          <Gear size={18} />
        </button>
        <button className="ghost icon" title="About Husk" aria-label="About Husk" onClick={() => setAbout(true)}>
          <Info size={18} />
        </button>
      </header>
      <main>
        {scanning ? (
          <Scanning progress={progress} onCancel={() => api.cancelScan()} />
        ) : showResults ? (
          tab === "findings" ? (
            <Findings report={report} files={files} notify={showToast} />
          ) : tab === "env" ? (
            <EnvView report={report} notify={showToast} />
          ) : (
            <Programs report={report} />
          )
        ) : (
          settings && <Start key={JSON.stringify(settings)} settings={settings} error={error} onScan={scan} />
        )}
      </main>
      {settingsOpen && settings && (
        <SettingsDialog
          settings={settings}
          onSave={(s) => saveSettings(s).catch(() => {})}
          notify={showToast}
          onClose={() => setSettingsOpen(false)}
        />
      )}
      {about && (
        <AboutDialog
          updates={settings?.updates ?? true}
          onUpdates={setUpdates}
          found={update}
          busy={scanning}
          onInstall={installUpdate}
          notify={showToast}
          onClose={() => setAbout(false)}
        />
      )}
      {toast}
    </div>
  );
}
