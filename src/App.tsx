import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { Lock, Moon, Search, Sun } from "lucide-react";
import { useCallback, useEffect, useMemo, useState } from "react";
import { isToolId, shortcutMap, toolById, tools, type ToolId } from "./catalog";
import { dispatchDrop } from "./lib/dropbus";
import { api } from "./lib/api";
import { messageOf } from "./lib/format";
import { filterJumps } from "./search";
import { ShellProvider, type ToastTone } from "./shell";
import { UpdateBanner } from "./updates";
import { Background } from "./views/Background";
import { Clipboard } from "./views/Clipboard";
import { Color } from "./views/Color";
import { Convert } from "./views/Convert";
import { Dev } from "./views/Dev";
import { Focus } from "./views/Focus";
import { Home } from "./views/Home";
import { License } from "./views/License";
import { Notes } from "./views/Notes";
import { Ocr } from "./views/Ocr";
import { Pdf } from "./views/Pdf";
import { Qr } from "./views/Qr";
import { Reminders } from "./views/Reminders";
import { Settings } from "./views/Settings";
import { Snippets } from "./views/Snippets";
import { Tasks } from "./views/Tasks";
import { Units } from "./views/Units";

type Toast = { id: number; text: string; tone: ToastTone };
type Theme = "light" | "dark";

function readTheme(): Theme {
  return document.documentElement.dataset.theme === "light" ? "light" : "dark";
}

export function App() {
  const [tool, setTool] = useState<ToolId>("home");
  const [theme, setTheme] = useState<Theme>(readTheme);
  const [palette, setPalette] = useState(false);
  const [query, setQuery] = useState("");
  const [active, setActive] = useState(0);
  const [toasts, setToasts] = useState<Toast[]>([]);
  const [dragging, setDragging] = useState(false);
  const [inbox, setInbox] = useState<string[] | null>(null);
  const [action, setAction] = useState<string | null>(null);
  const [updatesAuto, setUpdatesAuto] = useState(true);
  const [entitled, setEntitled] = useState(true);

  const toast = useCallback((text: string, tone: ToastTone = "ok") => {
    const id = Date.now() + Math.random();
    setToasts((current) => [...current.slice(-3), { id, text, tone }]);
    window.setTimeout(() => {
      setToasts((current) => current.filter((item) => item.id !== id));
    }, 3600);
  }, []);

  const clearInbox = useCallback(() => setInbox(null), []);
  const clearAction = useCallback(() => setAction(null), []);

  const go = useCallback((id: ToolId, paths?: string[], nextAction?: string) => {
    if (paths?.length) setInbox(paths);
    setAction(nextAction ?? null);
    setTool(id);
    setPalette(false);
    setQuery("");
  }, []);

  const toggleTheme = useCallback(() => {
    const next = theme === "dark" ? "light" : "dark";
    document.documentElement.dataset.theme = next;
    localStorage.setItem("onekit-theme", next);
    setTheme(next);
  }, [theme]);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      const meta = event.metaKey || event.ctrlKey;
      if (meta && event.key.toLowerCase() === "k") {
        event.preventDefault();
        setPalette((open) => !open);
        setQuery("");
        setActive(0);
      }
      if (event.key === "Escape") setPalette(false);
      if (meta && event.shiftKey && event.key.toLowerCase() === "d") {
        event.preventDefault();
        toggleTheme();
      }
      if (meta && !event.shiftKey && shortcutMap[event.key]) {
        event.preventDefault();
        go(shortcutMap[event.key]);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [go, toggleTheme]);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let alive = true;
    let webview;
    try {
      webview = getCurrentWebview();
    } catch {
      return () => {
        alive = false;
      };
    }
    void webview
      .onDragDropEvent((event) => {
        if (event.payload.type === "enter") setDragging(true);
        if (event.payload.type === "over") setDragging(true);
        if (event.payload.type === "leave") setDragging(false);
        if (event.payload.type === "drop") {
          setDragging(false);
          dispatchDrop(event.payload.paths);
        }
      })
      .then((stop) => {
        if (alive) unlisten = stop;
        else stop();
      })
      .catch(() => {
        /* Browser preview has no webview drop channel. */
      });
    return () => {
      alive = false;
      unlisten?.();
    };
  }, []);

  useEffect(() => {
    const stops: Array<() => void> = [];
    let alive = true;
    const keep = (unlisten: () => void) => {
      if (alive) stops.push(unlisten);
      else unlisten();
    };
    void listen<string>("onekit-toast", (event) => {
      if (event.payload) toast(event.payload, "err");
    }).then(keep).catch(() => undefined);
    void listen<string>("onekit-note", (event) => {
      if (event.payload) toast(event.payload);
    }).then(keep).catch(() => undefined);
    void listen<{ tool: string; action: string; paths: string[] }>("onekit-nav", (event) => {
      if (!isToolId(event.payload.tool)) return;
      go(event.payload.tool, event.payload.paths, event.payload.action || undefined);
    }).then(keep).catch(() => undefined);
    const onAuto = (event: Event) => {
      const detail = (event as CustomEvent<boolean>).detail;
      if (typeof detail === "boolean") setUpdatesAuto(detail);
    };
    window.addEventListener("onekit-updates-auto", onAuto);
    const onLicense = (event: Event) => {
      const detail = (event as CustomEvent<boolean>).detail;
      if (typeof detail === "boolean") setEntitled(detail);
    };
    window.addEventListener("onekit-license", onLicense);
    void api.license().then((status) => {
      if (alive) setEntitled(status.unlocked);
    }).catch(() => undefined);
    void api.settings().then((settings) => {
      if (!alive) return;
      setUpdatesAuto(settings.updatesAuto);
      if (settings.hotkeyError) toast(settings.hotkeyError, "err");
    }).catch(() => undefined);
    return () => {
      alive = false;
      window.removeEventListener("onekit-updates-auto", onAuto);
      window.removeEventListener("onekit-license", onLicense);
      stops.forEach((stop) => stop());
    };
  }, [go, toast]);

  const shell = useMemo(
    () => ({ toast, go, inbox, clearInbox, action, clearAction, entitled }),
    [toast, go, inbox, clearInbox, action, clearAction, entitled],
  );
  const current = toolById(tool);
  const matches = filterJumps(query);

  const runJump = (index: number) => {
    const jump = matches[index];
    if (!jump) return;
    if (jump.capture) {
      setPalette(false);
      void api.beginCapture().catch((err: unknown) => toast(String(err), "err"));
      return;
    }
    if (jump.ocr) {
      setPalette(false);
      void api.beginOcr().catch((err: unknown) => toast(messageOf(err), "err"));
      return;
    }
    if (jump.tool) go(jump.tool, undefined, jump.action);
  };

  return (
    <ShellProvider value={shell}>
      <div className="flex h-full">
        <aside className="flex w-[248px] shrink-0 flex-col border-r border-line bg-raised/80 px-3 py-4">
          <div className="mb-4 flex items-center gap-2 px-2">
            <span className="mark" aria-hidden>
              <svg width="14" height="16" viewBox="0 0 14 16" fill="none">
                <path d="M6.2 1.2h1.7L8 12.2H5.9L6.2 1.2Z" fill="currentColor" />
                <path d="M3.2 3.4 6.3 1.4" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" />
                <circle cx="7.1" cy="14.2" r="1.15" fill="#7dcebb" />
              </svg>
            </span>
            <div>
              <div className="font-display text-xl leading-none tracking-tight">OneKit</div>
              <div className="text-[11px] text-faint">Local tools</div>
            </div>
          </div>
          <button className="mb-4 flex items-center gap-2 rounded-2xl border border-line bg-sunken px-3 py-2 text-left text-sm text-muted" onClick={() => setPalette(true)}>
            <Search size={14} />
            <span className="flex-1">Search</span>
            <span className="kbd">Ctrl K</span>
          </button>
          <nav className="grid gap-3 overflow-auto app-scroll">
            {(["Workspace", "Image", "Organize", "Documents", "Developer"] as const).map((group) => (
              <div key={group}>
                <div className="px-2 pb-1 text-[10px] uppercase tracking-[0.16em] text-faint">{group}</div>
                {tools.filter((item) => item.group === group).map((item) => {
                  const Icon = item.icon;
                  const selected = item.id === tool;
                  return (
                    <button
                      key={item.id}
                      className={`flex w-full items-center gap-2 rounded-xl px-2 py-1.5 text-left text-sm ${selected ? "bg-sunken text-ink" : "text-muted hover:bg-sunken/70 hover:text-ink"}`}
                      onClick={() => go(item.id)}
                    >
                      <Icon size={16} />
                      <span className="flex-1">{item.label}</span>
                      {item.pro && !entitled ? <Lock size={12} aria-label="Pro" /> : null}
                      {item.shortcut ? <span className="kbd">{item.shortcut}</span> : null}
                    </button>
                  );
                })}
              </div>
            ))}
          </nav>
          <div className="mt-auto px-2 pt-3 text-[11px] text-faint">v0.3.0 · local license</div>
        </aside>

        <main className="flex min-w-0 flex-1 flex-col">
          <UpdateBanner auto={updatesAuto} toast={toast} />
          <header className="flex items-start justify-between gap-4 px-7 pb-2 pt-5">
            <div>
              <h1 className="font-display text-[40px] leading-none tracking-tight">{current.title}</h1>
              <p className="mt-2 max-w-2xl text-sm text-muted">{current.blurb}</p>
            </div>
            <button className="rounded-full border border-line bg-raised p-2" onClick={toggleTheme} aria-label="Toggle theme">
              {theme === "dark" ? <Sun size={16} /> : <Moon size={16} />}
            </button>
          </header>
          <div key={tool} className="rise app-scroll min-h-0 flex-1 overflow-auto px-7 pb-7 pt-3">
            {tool === "home" ? <Home /> : null}
            {tool === "background" ? <Background inbox={inbox} /> : null}
            {tool === "convert" ? <Convert inbox={inbox} /> : null}
            {tool === "notes" ? <Notes /> : null}
            {tool === "tasks" ? <Tasks /> : null}
            {tool === "pdf" ? <Pdf inbox={inbox} /> : null}
            {tool === "qr" ? <Qr inbox={inbox} /> : null}
            {tool === "dev" ? <Dev /> : null}
            {tool === "color" ? <Color /> : null}
            {tool === "units" ? <Units /> : null}
            {tool === "focus" ? <Focus /> : null}
            {tool === "reminders" ? <Reminders /> : null}
            {tool === "clipboard" ? <Clipboard /> : null}
            {tool === "ocr" ? <Ocr /> : null}
            {tool === "snippets" ? <Snippets /> : null}
            {tool === "license" ? <License /> : null}
            {tool === "settings" ? <Settings /> : null}
          </div>
        </main>
      </div>

      {dragging ? (
        <div className="drop-veil">
          <div className="rounded-full bg-raised px-5 py-3 text-sm shadow-[var(--shadow)]">Drop into {current.label}</div>
        </div>
      ) : null}

      {palette ? (
        <div className="fixed inset-0 z-50 grid place-items-start bg-black/35 px-4 pt-[12vh]" onMouseDown={() => setPalette(false)}>
          <div className="w-full max-w-lg overflow-hidden rounded-3xl border border-line bg-raised shadow-[var(--shadow)]" onMouseDown={(event) => event.stopPropagation()}>
            <input
              autoFocus
              className="w-full bg-transparent px-4 py-4 text-base outline-none"
              placeholder="Tools, a new note, or a screenshot"
              value={query}
              onChange={(event) => { setQuery(event.target.value); setActive(0); }}
              onKeyDown={(event) => {
                if (event.key === "ArrowDown") {
                  event.preventDefault();
                  setActive((index) => Math.min(matches.length - 1, index + 1));
                }
                if (event.key === "ArrowUp") {
                  event.preventDefault();
                  setActive((index) => Math.max(0, index - 1));
                }
                if (event.key === "Enter") runJump(active);
              }}
            />
            <ul className="max-h-80 overflow-auto border-t border-line p-2">
              {matches.map((item, index) => {
                const Icon = item.icon;
                return (
                  <li key={item.id}>
                    <button
                      className={`flex w-full items-center gap-3 rounded-2xl px-3 py-2 text-left ${index === active ? "bg-sunken" : ""}`}
                      onMouseEnter={() => setActive(index)}
                      onClick={() => runJump(index)}
                    >
                      <Icon size={16} />
                      <span className="flex-1">
                        <span className="block text-sm">{item.label}</span>
                        <span className="block text-xs text-faint">{item.blurb}</span>
                      </span>
                      {item.shortcut ? <span className="kbd">{item.shortcut}</span> : null}
                    </button>
                  </li>
                );
              })}
              {matches.length === 0 ? <li className="px-3 py-6 text-sm text-muted">Nothing matches.</li> : null}
            </ul>
            <div className="flex items-center justify-between border-t border-line px-4 py-2 text-[11px] text-faint">
              <span>Ctrl 1–9 and 0 switch tools</span>
              <button onClick={toggleTheme}>{theme === "dark" ? "Light theme" : "Dark theme"}</button>
            </div>
          </div>
        </div>
      ) : null}

      <div className="pointer-events-none fixed bottom-4 right-4 z-50 grid gap-2">
        {toasts.map((item) => (
          <div key={item.id} className={`pointer-events-auto rounded-2xl border px-4 py-2 text-sm shadow-[var(--shadow)] ${item.tone === "err" ? "border-danger bg-raised text-danger" : "border-line bg-raised"}`}>
            {item.text}
          </div>
        ))}
      </div>
    </ShellProvider>
  );
}
