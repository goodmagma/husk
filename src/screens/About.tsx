import { useEffect, useState } from "react";
import { BookOpen, Download, ExternalLink, FileText, RefreshCw } from "lucide-react";
import { api, type AboutInfo, type UpdateInfo } from "../api";
import { Dialog, Logo } from "../ui";

/** "About Husk": version, project page, licences and updates, as in PhotoCoop. */
export function AboutDialog(props: {
  /** The automatic check, from the settings. */
  updates: boolean;
  onUpdates: (on: boolean) => void;
  /** A newer version found by the background check or by "Check for updates". */
  found: UpdateInfo | null;
  /** A scan is running: no update now. */
  busy: boolean;
  onInstall: () => void;
  notify: (text: string) => void;
  onClose: () => void;
}) {
  const { notify } = props;
  const [info, setInfo] = useState<AboutInfo | null>(null);
  /** Result of "Check for updates": null before, "none" when up to date. */
  const [check, setCheck] = useState<"checking" | "none" | null>(null);

  useEffect(() => {
    api.aboutInfo().then(setInfo, (e) => notify(String(e)));
  }, [notify]);

  const run = (call: () => Promise<void>, error: (e: unknown) => string = String) => call().catch((e) => notify(error(e)));

  const checkNow = () => {
    setCheck("checking");
    api.checkUpdate().then(
      // A version found also arrives as `update-available`, which sets `found`.
      (u) => setCheck(u ? null : "none"),
      (e) => {
        // Usually no network, or no release published yet: the raw text is technical.
        console.warn("update check:", e);
        setCheck(null);
        notify("Cannot reach GitHub to check for updates.");
      },
    );
  };

  return (
    <Dialog onClose={props.onClose}>
      <div className="about">
        <div className="about-icon">
          <Logo size={72} />
        </div>
        <h2>Husk</h2>
        <p className="about-version">Version {info?.version ?? "…"}</p>
        <p>Finds the folders and files left behind by uninstalled programs. It only reads: nothing is ever deleted.</p>
        <div className="about-links">
          <button onClick={() => run(() => api.openRepository())} title={info?.repository}>
            <ExternalLink size={16} />
            GitHub
          </button>
          <button className="secondary" onClick={() => run(() => api.openRepository("contributing"))}>
            <BookOpen size={16} />
            Contribute
          </button>
          <button className="ghost" onClick={() => run(api.openLicenses, (e) => `The licences are not installed here: ${e}`)}>
            <FileText size={16} />
            Licences
          </button>
        </div>
        <div className="about-update">
          {props.found ? (
            <>
              <button onClick={props.onInstall} disabled={props.busy}>
                <Download size={16} />
                Install version {props.found.version}
              </button>
              {props.busy && <p className="about-version">Available when the scan ends.</p>}
            </>
          ) : (
            <button className="ghost" onClick={checkNow} disabled={check === "checking"}>
              <RefreshCw size={16} />
              {check === "checking" ? "Checking…" : "Check for updates"}
            </button>
          )}
          {check === "none" && !props.found && <p className="about-version">Husk is up to date.</p>}
        </div>
        <label className="check about-auto">
          <input type="checkbox" checked={props.updates} onChange={(e) => props.onUpdates(e.target.checked)} />
          <span>
            Check for updates automatically
            <small>At start and every few hours. Only the list of releases is downloaded from GitHub.</small>
          </span>
        </label>
        <p className="about-legal">© 2026 goodmagma · MIT License</p>
        <div className="actions-row end">
          <button className="ghost" onClick={props.onClose}>
            Close
          </button>
        </div>
      </div>
    </Dialog>
  );
}
