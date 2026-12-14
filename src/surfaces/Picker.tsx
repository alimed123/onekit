import { useEffect, useState } from "react";
import { api } from "../lib/api";
import { ClipboardBoard } from "../views/Clipboard";

export function Picker() {
  const [hint, setHint] = useState("");

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        void api.dismiss();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  return (
    <div className="surface-shell">
      <div className="surface-card">
        <div className="px-4 pt-3 text-[11px] uppercase tracking-[0.16em] text-faint" data-tauri-drag-region>
          Clipboard
        </div>
        <div className="px-3 pb-3">
          <ClipboardBoard
            compact
            onUse={async (id) => {
              const result = await api.pasteClip(id);
              setHint(result.message);
              return result.message;
            }}
          />
          {hint ? <p className="px-1 pt-2 text-sm text-muted">{hint}</p> : null}
        </div>
      </div>
    </div>
  );
}
