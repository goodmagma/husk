/** Small pieces shared by the screens. */
import { Fragment, useCallback, useEffect, useRef, useState, type ReactNode } from "react";
import type { Status } from "./api";
import { STATUS_LABEL } from "./format";

export function Logo({ size = 26 }: { size?: number }) {
  return <img src="/app-icon.svg" alt="" width={size} height={size} />;
}

export function StatusTag({ status, short }: { status: Status; short?: string }) {
  return <span className={`tag s-${status}`}>{short ?? STATUS_LABEL[status]}</span>;
}

/** A path that wraps after its separators rather than inside a name; copying it gives the plain path. */
export function PathText({ path }: { path: string }) {
  const parts = path.split(/(?<=[\\/])/);
  return (
    <>
      {parts.map((p, i) => (
        <Fragment key={i}>
          {i > 0 && <wbr />}
          {p}
        </Fragment>
      ))}
    </>
  );
}

/** A message that goes away by itself. */
export function useToast(): [ReactNode, (text: string) => void] {
  const [text, setText] = useState<string | null>(null);
  const timer = useRef<number | undefined>(undefined);
  // The same function at every render: callers list it among the dependencies of effects.
  const show = useCallback((value: string) => {
    window.clearTimeout(timer.current);
    setText(value);
    timer.current = window.setTimeout(() => setText(null), 4000);
  }, []);
  useEffect(() => () => window.clearTimeout(timer.current), []);
  return [
    text ? (
      <div className="toast" role="status">
        {text}
      </div>
    ) : null,
    show,
  ];
}

/** Esc closes a dialog. */
function useDialogKeys(onClose: () => void) {
  const close = useRef(onClose);
  close.current = onClose;
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && close.current();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);
}

export function Dialog(props: { onClose: () => void; children: ReactNode }) {
  useDialogKeys(props.onClose);
  return (
    <div className="dialog-back" onClick={(e) => e.target === e.currentTarget && props.onClose()}>
      <div className="dialog" role="dialog" aria-modal="true">
        {props.children}
      </div>
    </div>
  );
}

/** Copies text to the clipboard; false when the system refuses. */
export async function copyText(text: string): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    return false;
  }
}
