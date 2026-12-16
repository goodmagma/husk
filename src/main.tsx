import React from "react";
import ReactDOM from "react-dom/client";
import { App } from "./App";
import { initTheme } from "./theme";
import "./styles.css";

// The menu of the right button is the browser's: going back, reloading or printing make no sense
// here. Text fields keep theirs, to paste.
document.addEventListener("contextmenu", (e) => {
  const field = (e.target as Element).closest?.("input, textarea");
  if (!field?.matches(":not([type]), [type=text], [type=search], textarea")) e.preventDefault();
});

initTheme().then(() => {
  ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
    <React.StrictMode>
      <App />
    </React.StrictMode>,
  );
});
