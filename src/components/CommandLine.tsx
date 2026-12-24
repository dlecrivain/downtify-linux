import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";

/** A command for the terminal, with a button to copy it. */
export function CommandLine({ text }: { text: string }) {
  const [copied, setCopied] = useState(false);
  return (
    <div className="row command">
      <code className="path">{text}</code>
      <button className="ghost small" onClick={() => invoke("plugin:clipboard-manager|write_text", { text }).then(() => setCopied(true), () => {})}>
        {copied ? "Copied" : "Copy"}
      </button>
    </div>
  );
}
