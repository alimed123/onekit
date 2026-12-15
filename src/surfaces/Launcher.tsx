import { useEffect, useState } from "react";
import { api, type QuickValue } from "../lib/api";
import { messageOf } from "../lib/format";
import { filterJumps, type Jump } from "../search";

export function Launcher() {
  const [query, setQuery] = useState("");
  const [active, setActive] = useState(0);
  const [calc, setCalc] = useState<QuickValue | null>(null);
  const [notice, setNotice] = useState("");
  const matches = filterJumps(query);
  const rows = calc ? matches.length + 1 : matches.length;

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

  useEffect(() => {
    const text = query.trim();
    if (!text) {
      setCalc(null);
      return;
    }
    let alive = true;
    const timer = window.setTimeout(() => {
      void api.quickEval(text).then((value) => {
        if (alive) setCalc(value);
      }).catch(() => {
        if (alive) setCalc(null);
      });
    }, 80);
    return () => {
      alive = false;
      window.clearTimeout(timer);
    };
  }, [query]);

  const run = async (jump: Jump) => {
    try {
      if (jump.capture) {
        await api.beginCapture();
        return;
      }
      if (jump.ocr) {
        await api.beginOcr();
        return;
      }
      if (jump.tool) {
        await api.navigate({ tool: jump.tool, action: jump.action ?? "", paths: [] });
      }
    } catch (err) {
      setNotice(messageOf(err));
    }
  };

  const copyCalc = async () => {
    if (!calc) return;
    try {
      await api.quickCopy(calc.copy);
      setNotice(`Copied ${calc.display}`);
      await api.dismiss();
    } catch (err) {
      setNotice(messageOf(err));
    }
  };

  const choose = (index: number) => {
    if (calc && index === 0) {
      void copyCalc();
      return;
    }
    const jump = matches[calc ? index - 1 : index];
    if (jump) void run(jump);
  };

  return (
    <div className="surface-shell">
      <div className="surface-card" data-tauri-drag-region>
        <div className="flex items-center gap-2 px-4 pt-3 text-[11px] uppercase tracking-[0.16em] text-faint" data-tauri-drag-region>
          <span className="mark" aria-hidden>
            <svg width="12" height="14" viewBox="0 0 14 16" fill="none">
              <path d="M6.2 1.2h1.7L8 12.2H5.9L6.2 1.2Z" fill="currentColor" />
              <circle cx="7.1" cy="14.2" r="1.15" fill="#7dcebb" />
            </svg>
          </span>
          OneKit
        </div>
        <input
          autoFocus
          className="w-full bg-transparent px-4 py-3 text-lg outline-none"
          placeholder="Search tools, or type 10 km to mi"
          value={query}
          onChange={(event) => {
            setQuery(event.target.value);
            setActive(0);
          }}
          onKeyDown={(event) => {
            if (event.key === "ArrowDown") {
              event.preventDefault();
              setActive((index) => Math.min(rows - 1, index + 1));
            }
            if (event.key === "ArrowUp") {
              event.preventDefault();
              setActive((index) => Math.max(0, index - 1));
            }
            if (event.key === "Enter") {
              event.preventDefault();
              choose(active);
            }
          }}
        />
        {notice ? <p className="px-4 pb-2 text-sm text-muted">{notice}</p> : null}
        <ul className="max-h-[380px] overflow-auto border-t border-line p-2 app-scroll">
          {calc ? (
            <li>
              <button
                className={`flex w-full items-center gap-3 rounded-2xl px-3 py-2 text-left ${active === 0 ? "bg-sunken" : ""}`}
                onMouseEnter={() => setActive(0)}
                onClick={() => void copyCalc()}
              >
                <span className="flex-1">
                  <span className="block font-display text-2xl tracking-tight">{calc.display}</span>
                  <span className="block text-xs text-faint">{calc.kind === "unit" ? "Unit conversion" : "Calculator"} · Enter copies it</span>
                </span>
              </button>
            </li>
          ) : null}
          {matches.map((jump, index) => {
            const row = calc ? index + 1 : index;
            const Icon = jump.icon;
            return (
              <li key={jump.id}>
                <button
                  className={`flex w-full items-center gap-3 rounded-2xl px-3 py-2 text-left ${row === active ? "bg-sunken" : ""}`}
                  onMouseEnter={() => setActive(row)}
                  onClick={() => void run(jump)}
                >
                  <Icon size={16} />
                  <span className="flex-1">
                    <span className="block text-sm">{jump.label}</span>
                    <span className="block text-xs text-faint">{jump.blurb}</span>
                  </span>
                  {jump.shortcut ? <span className="kbd">{jump.shortcut}</span> : null}
                </button>
              </li>
            );
          })}
        </ul>
        <div className="border-t border-line px-4 py-2 text-[11px] text-faint">Esc closes · {/Mac/i.test(navigator.userAgent) ? "Option Space" : "Alt Space"} from anywhere</div>
      </div>
    </div>
  );
}
