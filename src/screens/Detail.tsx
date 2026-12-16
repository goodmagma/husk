import { Copy, FolderOpen, MessageSquarePlus, TriangleAlert, X } from "lucide-react";
import { api, type Finding } from "../api";
import { STATUS_HINT, bytes, dateTime, int, kindLabel } from "../format";
import { PathText, StatusTag, copyText } from "../ui";

/** The selected row: what Husk knows about it and what to do next. */
export function Detail(props: { finding: Finding; notify: (text: string) => void; onClose: () => void }) {
  const f = props.finding;
  const notes = f.details ? f.details.split(" · ") : [];
  const guessed = f.source === "heuristic" && (f.status === "orphan" || f.status === "suspect" || f.status === "portable");

  const reveal = () => api.revealPath(f.path).catch((e) => props.notify(String(e)));
  const copy = () => copyText(f.path).then((ok) => props.notify(ok ? "Path copied" : "Cannot copy the path"));

  return (
    <aside className="detail">
      <header>
        <StatusTag status={f.status} />
        <span className="spacer" />
        <button className="ghost icon" aria-label="Close" onClick={props.onClose}>
          <X size={18} />
        </button>
      </header>
      <h3 className="detail-path"><PathText path={f.path} /></h3>
      <p className="muted small">{STATUS_HINT[f.status]}</p>
      {f.kind === "data" && (
        <div className="alert">
          <TriangleAlert size={18} className="ic" />
          <span>It holds user data (documents, projects, saves): keep a copy of what you need before deleting it.</span>
        </div>
      )}
      <dl>
        {f.match && (
          <>
            <dt>Match</dt>
            <dd>{f.match}</dd>
          </>
        )}
        <dt>Type</dt>
        <dd>{f.type === "files" ? (f.files === 1 ? "File" : "Files matching a pattern") : "Folder"}</dd>
        {f.kind && (
          <>
            <dt>Content</dt>
            <dd>{kindLabel(f.kind)}</dd>
          </>
        )}
        <dt>Size</dt>
        <dd>
          {bytes(f.size)} · {int(f.files)} {f.files === 1 ? "file" : "files"}
        </dd>
        <dt>Modified</dt>
        <dd>{f.lastWrite ? dateTime(f.lastWrite) : "-"}</dd>
        <dt>Area</dt>
        <dd>{f.area}</dd>
        <dt>Found by</dt>
        <dd>{f.source === "dictionary" ? "Dictionary (known program)" : f.source === "heuristic" ? "Heuristic (guessed from the name)" : "-"}</dd>
      </dl>
      {notes.length > 0 && (
        <ul className="notes">
          {notes.map((n) => (
            <li key={n}>{n}</li>
          ))}
        </ul>
      )}
      <div className="detail-actions">
        <button onClick={reveal}>
          <FolderOpen size={16} />
          Show in folder
        </button>
        <button className="secondary" onClick={copy}>
          <Copy size={16} />
          Copy path
        </button>
      </div>
      {guessed && (
        <div className="contribute">
          <p className="small muted">
            Do you know which program created it? Tell us, and the next version will recognize it.
          </p>
          <button className="ghost small" onClick={() => api.openRepository("new-program").catch((e) => props.notify(String(e)))}>
            <MessageSquarePlus size={15} />
            Report this program
          </button>
        </div>
      )}
      <p className="small muted detail-foot">Husk never deletes anything: check the folder, then delete it yourself.</p>
    </aside>
  );
}
