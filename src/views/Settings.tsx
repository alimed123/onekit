import { useEffect, useState, type KeyboardEvent } from "react";
import { api, type Settings as SettingsView } from "../lib/api";
import { messageOf } from "../lib/format";
import { useShell } from "../shell";
import { requestUpdateCheck } from "../updates";
import { field, primary, quiet } from "../ui";

function macOs(): boolean {
  return /Mac/i.test(navigator.userAgent);
}

function chord(event: KeyboardEvent<HTMLInputElement>): string | null {
  if (["Control", "Shift", "Alt", "Meta"].includes(event.key)) return null;
  const mac = macOs();
  const parts: string[] = [];
  if (mac && event.metaKey) parts.push("Cmd");
  if (mac && event.ctrlKey) parts.push("Ctrl");
  if (!mac && event.ctrlKey) parts.push("Ctrl");
  if (!mac && event.metaKey) parts.push("Win");
  if (event.altKey) parts.push(mac ? "Option" : "Alt");
  if (event.shiftKey) parts.push("Shift");
  const named: Record<string, string> = {
    " ": "Space",
    Escape: "Esc",
    ArrowUp: "Up",
    ArrowDown: "Down",
    ArrowLeft: "Left",
    ArrowRight: "Right",
  };
  const key = named[event.key] ?? (event.key.length === 1 ? event.key.toUpperCase() : event.key);
  parts.push(key);
  if (parts.length < 2) return "";
  return parts.join("+");
}

export function Settings() {
  const { toast, go } = useShell();
  const [draft, setDraft] = useState<SettingsView | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    let alive = true;
    void api.settings().then((next) => {
      if (alive) setDraft(next);
    }).catch((err: unknown) => toast(messageOf(err), "err"));
    return () => {
      alive = false;
    };
  }, [toast]);

  const patch = (partial: Partial<SettingsView>) => {
    setDraft((current) => (current ? { ...current, ...partial } : current));
  };

  const onChord = (key: "launcherHotkey" | "clipboardHotkey" | "screenshotHotkey" | "ocrHotkey") => (event: KeyboardEvent<HTMLInputElement>) => {
    event.preventDefault();
    const next = chord(event);
    if (next === null) return;
    if (!next) {
      toast(macOs() ? "Add Command, Option, Control, or Shift. A bare key would get in the way of typing." : "Add Alt, Ctrl, or Shift. A bare key would get in the way of typing.", "err");
      return;
    }
    patch({ [key]: next });
  };

  const resume = () => {
    void api.resumeHotkeys().catch((err: unknown) => toast(messageOf(err), "err"));
  };

  const save = async () => {
    if (!draft) return;
    setBusy(true);
    try {
      const next = await api.saveSettings({
        launcherHotkey: draft.launcherHotkey,
        clipboardHotkey: draft.clipboardHotkey,
        screenshotHotkey: draft.screenshotHotkey,
        keepInTray: draft.keepInTray,
        launchAtStartup: draft.launchAtStartup,
        clipboardPaused: draft.clipboardPaused,
        clipboardCap: Number(draft.clipboardCap) || 200,
        updatesAuto: draft.updatesAuto,
        expanderPaused: draft.expanderPaused,
        ocrHotkey: draft.ocrHotkey,
      });
      setDraft(next);
      window.dispatchEvent(new CustomEvent("onekit-updates-auto", { detail: next.updatesAuto }));
      toast("Settings saved.");
    } catch (err) {
      toast(messageOf(err), "err");
    } finally {
      setBusy(false);
    }
  };

  if (!draft) {
    return <p className="text-sm text-muted">Loading settings…</p>;
  }

  return (
    <div className="grid max-w-2xl gap-4">
      {draft.hotkeyError ? (
        <p className="rounded-2xl border border-danger bg-raised px-4 py-3 text-sm text-danger">{draft.hotkeyError}</p>
      ) : null}
      <section className="grid gap-3 rounded-3xl border border-line bg-raised p-4">
        <h3 className="font-display text-2xl tracking-tight">Shortcuts</h3>
        <p className="text-sm text-muted">Click a field and press the shortcut. OneKit releases the current shortcuts while you record, then saves them when you press Save.</p>
        <label className="grid gap-1 text-sm">
          Quick launcher
          <input className={field} readOnly value={draft.launcherHotkey} onFocus={() => void api.suspendHotkeys()} onBlur={resume} onKeyDown={onChord("launcherHotkey")} />
        </label>
        <label className="grid gap-1 text-sm">
          Clipboard history
          <input className={field} readOnly value={draft.clipboardHotkey} onFocus={() => void api.suspendHotkeys()} onBlur={resume} onKeyDown={onChord("clipboardHotkey")} />
        </label>
        <label className="grid gap-1 text-sm">
          Screenshot
          <input className={field} readOnly value={draft.screenshotHotkey} onFocus={() => void api.suspendHotkeys()} onBlur={resume} onKeyDown={onChord("screenshotHotkey")} />
        </label>
        <label className="grid gap-1 text-sm">
          Screen OCR
          <input className={field} readOnly value={draft.ocrHotkey} onFocus={() => void api.suspendHotkeys()} onBlur={resume} onKeyDown={onChord("ocrHotkey")} />
        </label>
      </section>

      <section className="grid gap-3 rounded-3xl border border-line bg-raised p-4">
        <h3 className="font-display text-2xl tracking-tight">Window</h3>
        <label className="flex items-start gap-3 text-sm">
          <input type="checkbox" className="mt-1" checked={draft.keepInTray} onChange={(event) => patch({ keepInTray: event.target.checked })} />
          <span>
            <span className="block">Keep running in the tray</span>
            <span className="text-faint">Closing the window hides OneKit. Shortcuts, clipboard history, and reminders keep working. Quit from the tray icon.</span>
          </span>
        </label>
        <label className="flex items-start gap-3 text-sm">
          <input type="checkbox" className="mt-1" checked={draft.launchAtStartup} onChange={(event) => patch({ launchAtStartup: event.target.checked })} />
          <span>
            <span className="block">Launch on startup</span>
            <span className="text-faint">Optional. OneKit starts hidden in the tray. On macOS this is a login item.</span>
          </span>
        </label>
      </section>

      <section className="grid gap-3 rounded-3xl border border-line bg-raised p-4">
        <h3 className="font-display text-2xl tracking-tight">Clipboard</h3>
        <label className="flex items-start gap-3 text-sm">
          <input type="checkbox" className="mt-1" checked={draft.clipboardPaused} onChange={(event) => patch({ clipboardPaused: event.target.checked })} />
          <span>
            <span className="block">Pause clipboard history</span>
            <span className="text-faint">Nothing new is stored until you turn this off. Existing items stay.</span>
          </span>
        </label>
        <label className="grid gap-1 text-sm">
          History size
          <input className={field} type="number" min={20} max={2000} value={draft.clipboardCap} onChange={(event) => patch({ clipboardCap: Number(event.target.value) })} />
          <span className="text-xs text-faint">Between 20 and 2000. Pinned items are not dropped to make room.</span>
        </label>
      </section>

      <section className="grid gap-3 rounded-3xl border border-line bg-raised p-4">
        <h3 className="font-display text-2xl tracking-tight">Text expander</h3>
        <label className="flex items-start gap-3 text-sm">
          <input type="checkbox" className="mt-1" checked={draft.expanderPaused} onChange={(event) => patch({ expanderPaused: event.target.checked })} />
          <span>
            <span className="block">Pause the text expander</span>
            <span className="text-faint">The same switch is in the tray. Snippets are not expanded while this is on.</span>
          </span>
        </label>
        <button className={quiet} type="button" onClick={() => go("license")}>Open license</button>
      </section>

      <section className="grid gap-3 rounded-3xl border border-line bg-raised p-4">
        <h3 className="font-display text-2xl tracking-tight">Updates</h3>
        <label className="flex items-start gap-3 text-sm">
          <input type="checkbox" className="mt-1" checked={draft.updatesAuto} onChange={(event) => patch({ updatesAuto: event.target.checked })} />
          <span>
            <span className="block">Check for updates automatically</span>
            <span className="text-faint">On startup, then every 6 hours. A newer version shows a banner you can ignore.</span>
          </span>
        </label>
        <div>
          <button className={quiet} type="button" onClick={() => requestUpdateCheck()}>Check for updates</button>
        </div>
      </section>

      <button className={primary} disabled={busy} onClick={() => void save()}>{busy ? "Saving…" : "Save settings"}</button>
    </div>
  );
}
