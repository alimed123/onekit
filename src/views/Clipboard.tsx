import { listen } from "@tauri-apps/api/event";
import { Pin, PinOff, Trash2 } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { api, type ClipItem, type Settings } from "../lib/api";
import { formatWhen, messageOf } from "../lib/format";
import type { ToastTone } from "../shell";
import { useShell } from "../shell";
import { Empty, field, primary, quiet } from "../ui";

export function ClipboardBoard({
  compact = false,
  onUse,
  toast,
}: {
  compact?: boolean;
  onUse?: (id: string) => Promise<string | void>;
  toast?: (text: string, tone?: ToastTone) => void;
}) {
  const [query, setQuery] = useState("");
  const [items, setItems] = useState<ClipItem[]>([]);
  const [active, setActive] = useState(0);
  const [previews, setPreviews] = useState<Record<string, string>>({});
  const [notice, setNotice] = useState("");
  const [settings, setSettings] = useState<Settings | null>(null);

  const load = useCallback(async () => {
    try {
      setItems(await api.clips(query));
    } catch (err) {
      setNotice(messageOf(err));
    }
  }, [query]);

  useEffect(() => {
    const timer = window.setTimeout(() => {
      void load();
    }, 0);
    return () => window.clearTimeout(timer);
  }, [load]);

  useEffect(() => {
    let stop: (() => void) | undefined;
    let alive = true;
    void listen("clipboard-changed", () => {
      void load();
    }).then((unlisten) => {
      if (alive) stop = unlisten;
      else unlisten();
    });
    return () => {
      alive = false;
      stop?.();
    };
  }, [load]);

  useEffect(() => {
    if (compact) return;
    let alive = true;
    void api.settings().then((next) => {
      if (alive) setSettings(next);
    }).catch(() => undefined);
    return () => {
      alive = false;
    };
  }, [compact]);

  useEffect(() => {
    const item = items[active];
    if (!item || item.kind !== "image" || previews[item.id]) return;
    let alive = true;
    void api.clipPreview(item.id).then((url) => {
      if (alive && url) setPreviews((current) => ({ ...current, [item.id]: url }));
    }).catch(() => undefined);
    return () => {
      alive = false;
    };
  }, [active, items, previews]);

  const chooseItem = async (id: string) => {
    try {
      if (onUse) {
        const message = await onUse(id);
        if (message) setNotice(message);
        return;
      }
      const result = await api.pasteClip(id);
      setNotice(result.message);
      toast?.(result.message, result.pasted ? "ok" : "err");
    } catch (err) {
      const text = messageOf(err);
      setNotice(text);
      toast?.(text, "err");
    }
  };

  const togglePause = async () => {
    if (!settings) return;
    try {
      const next = await api.saveSettings({
        launcherHotkey: settings.launcherHotkey,
        clipboardHotkey: settings.clipboardHotkey,
        screenshotHotkey: settings.screenshotHotkey,
        keepInTray: settings.keepInTray,
        launchAtStartup: settings.launchAtStartup,
        clipboardPaused: !settings.clipboardPaused,
        clipboardCap: settings.clipboardCap,
        ocrHotkey: settings.ocrHotkey,
        updatesAuto: settings.updatesAuto,
        expanderPaused: settings.expanderPaused,
        reminderDelivery: settings.reminderDelivery,
      });
      setSettings(next);
      toast?.(next.clipboardPaused ? "Clipboard history is paused." : "Clipboard history is watching again.");
    } catch (err) {
      toast?.(messageOf(err), "err");
    }
  };

  return (
    <div className="grid gap-3">
      <input
        autoFocus={compact}
        className={field}
        placeholder={compact ? "Search clipboard" : "Search text you copied"}
        value={query}
        onChange={(event) => {
          setQuery(event.target.value);
          setActive(0);
        }}
        onKeyDown={(event) => {
          if (event.key === "ArrowDown") {
            event.preventDefault();
            setActive((index) => Math.min(items.length - 1, index + 1));
          }
          if (event.key === "ArrowUp") {
            event.preventDefault();
            setActive((index) => Math.max(0, index - 1));
          }
          if (event.key === "Enter" && items[active]) {
            event.preventDefault();
            void chooseItem(items[active].id);
          }
        }}
      />
      {notice ? <p className="px-1 text-sm text-muted">{notice}</p> : null}
      {items.length === 0 ? (
        <Empty
          title={query ? "Nothing matches" : "Clipboard is empty"}
          body="Text and images you copy are kept on this computer. Password-manager copies are skipped when OneKit can tell."
        />
      ) : (
        <ul className={`grid gap-2 overflow-auto app-scroll ${compact ? "max-h-[430px]" : ""}`}>
          {items.map((item, index) => (
            <li key={item.id}>
              <div className={`flex items-start gap-3 rounded-2xl border px-3 py-2 ${index === active ? "border-copper bg-sunken" : "border-line bg-raised"}`}>
                <button className="min-w-0 flex-1 text-left" onClick={() => void chooseItem(item.id)} onMouseEnter={() => setActive(index)}>
                  {item.kind === "image" && previews[item.id] ? (
                    <img src={previews[item.id]} alt="" className="mb-2 max-h-24 rounded-xl" />
                  ) : null}
                  <span className="block truncate text-sm">{item.preview || (item.kind === "image" ? "Image" : "Empty")}</span>
                  <span className="block text-xs text-faint">{formatWhen(item.createdAt)}{item.pinned ? " · pinned" : ""}</span>
                </button>
                <button
                  className="rounded-full p-1.5 text-muted hover:text-ink"
                  aria-label={item.pinned ? "Unpin" : "Pin"}
                  onClick={() => {
                    void api.pinClip(item.id, !item.pinned).then(load).catch((err: unknown) => setNotice(messageOf(err)));
                  }}
                >
                  {item.pinned ? <PinOff size={14} /> : <Pin size={14} />}
                </button>
                <button
                  className="rounded-full p-1.5 text-muted hover:text-danger"
                  aria-label="Delete"
                  onClick={() => {
                    void api.deleteClip(item.id).then(load).catch((err: unknown) => setNotice(messageOf(err)));
                  }}
                >
                  <Trash2 size={14} />
                </button>
              </div>
            </li>
          ))}
        </ul>
      )}
      {compact ? null : (
        <div className="flex flex-wrap items-center gap-2">
          <button className={quiet} onClick={() => void togglePause()} disabled={!settings}>
            {settings?.clipboardPaused ? "Resume watching" : "Pause watching"}
          </button>
          <button
            className={primary}
            onClick={() => {
              void api.clearClips().then(() => {
                toast?.("Unpinned clipboard items were cleared.");
                return load();
              }).catch((err: unknown) => toast?.(messageOf(err), "err"));
            }}
          >
            Clear unpinned
          </button>
          <span className="text-xs text-faint">
            {settings ? `Keeping ${settings.clipboardCap} items. Pinned ones stay.` : "History stays in the local database."}
          </span>
        </div>
      )}
    </div>
  );
}

export function Clipboard() {
  const { toast } = useShell();
  return <ClipboardBoard toast={toast} />;
}
