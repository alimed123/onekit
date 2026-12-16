import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useRef, useState } from "react";
import { api, type Reminder } from "../lib/api";
import { formatWhen, messageOf } from "../lib/format";
import { useShell } from "../shell";
import { Empty, field, primary, quiet } from "../ui";

const kinds = [
  { id: "none", label: "Once" },
  { id: "daily", label: "Daily" },
  { id: "weekly", label: "Weekly" },
  { id: "custom", label: "Custom" },
] as const;

const units = ["minutes", "hours", "days", "weeks"] as const;

const deliveries = [
  { id: "desktop", label: "Desktop" },
  { id: "slack", label: "Slack" },
  { id: "both", label: "Both" },
] as const;

function localInput(ms: number): string {
  const date = new Date(ms);
  const pad = (value: number) => String(value).padStart(2, "0");
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}T${pad(date.getHours())}:${pad(date.getMinutes())}`;
}

function fromLocal(value: string): number {
  const parsed = new Date(value).getTime();
  return Number.isFinite(parsed) ? parsed : Date.now() + 60 * 60 * 1000;
}

function statusLabel(item: Reminder): string {
  if (item.status === "pending") return "Missed";
  if (item.status === "snoozed") return `Snoozed until ${formatWhen(item.snoozeUntil ?? item.dueAt)}`;
  if (item.repeatKind === "none") return "Once";
  if (item.repeatKind === "custom") return `Every ${item.repeatEvery} ${item.repeatUnit}`;
  return item.repeatKind;
}

export function Reminders() {
  const { toast, action, clearAction } = useShell();
  const titleRef = useRef<HTMLInputElement>(null);
  const [items, setItems] = useState<Reminder[]>([]);
  const [includeDone, setIncludeDone] = useState(false);
  const [title, setTitle] = useState("");
  const [body, setBody] = useState("");
  const [when, setWhen] = useState(() => localInput(Date.now() + 60 * 60 * 1000));
  const [kind, setKind] = useState("none");
  const [every, setEvery] = useState(2);
  const [unit, setUnit] = useState<(typeof units)[number]>("hours");
  const [delivery, setDelivery] = useState("desktop");
  const [defaultDelivery, setDefaultDelivery] = useState("desktop");

  const load = useCallback(async () => {
    try {
      setItems(await api.reminders(includeDone));
    } catch (err) {
      toast(messageOf(err), "err");
    }
  }, [includeDone, toast]);

  useEffect(() => {
    const timer = window.setTimeout(() => {
      void load();
    }, 0);
    return () => window.clearTimeout(timer);
  }, [load]);

  useEffect(() => {
    let alive = true;
    void api.settings().then((next) => {
      if (!alive) return;
      setDefaultDelivery(next.reminderDelivery || "desktop");
      setDelivery(next.reminderDelivery || "desktop");
    }).catch(() => undefined);
    return () => {
      alive = false;
    };
  }, []);

  useEffect(() => {
    let stop: (() => void) | undefined;
    let alive = true;
    void listen("reminders-changed", () => {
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
    if (action !== "new") return;
    clearAction();
    titleRef.current?.focus();
  }, [action, clearAction]);

  const save = async () => {
    if (!title.trim()) return;
    try {
      await api.saveReminder({
        title: title.trim(),
        body: body.trim(),
        dueAt: fromLocal(when),
        repeatKind: kind,
        repeatEvery: every,
        repeatUnit: unit,
        delivery,
      });
      setTitle("");
      setBody("");
      toast("Reminder saved.");
      await load();
    } catch (err) {
      toast(messageOf(err), "err");
    }
  };

  return (
    <div className="grid gap-4">
      <form
        className="grid gap-3 rounded-3xl border border-line bg-raised p-4"
        onSubmit={(event) => {
          event.preventDefault();
          void save();
        }}
      >
        <input ref={titleRef} className={field} placeholder="Remind me to…" value={title} onChange={(event) => setTitle(event.target.value)} />
        <textarea className={`${field} min-h-16`} placeholder="Optional note" value={body} onChange={(event) => setBody(event.target.value)} />
        <div className="grid gap-2 md:grid-cols-[1fr_140px_auto]">
          <input className={field} type="datetime-local" value={when} onChange={(event) => setWhen(event.target.value)} />
          <select className={field} value={kind} onChange={(event) => setKind(event.target.value)}>
            {kinds.map((item) => <option key={item.id} value={item.id}>{item.label}</option>)}
          </select>
          <button className={primary} type="submit">Save reminder</button>
        </div>
        <label className="grid max-w-xs gap-1 text-sm">
          Deliver to
          <select className={field} value={delivery} onChange={(event) => setDelivery(event.target.value)}>
            {deliveries.map((item) => <option key={item.id} value={item.id}>{item.label}</option>)}
          </select>
          <span className="text-xs text-faint">
            Slack is part of Pro. Without Pro, or without a webhook in Settings, the reminder still shows on the desktop.
            {defaultDelivery ? ` The current default is ${defaultDelivery}.` : ""}
          </span>
        </label>
        {kind === "custom" ? (
          <div className="grid grid-cols-[120px_160px] gap-2">
            <input className={field} type="number" min={1} value={every} onChange={(event) => setEvery(Number(event.target.value) || 1)} />
            <select className={field} value={unit} onChange={(event) => setUnit(event.target.value as (typeof units)[number])}>
              {units.map((item) => <option key={item} value={item}>{item}</option>)}
            </select>
          </div>
        ) : null}
        <p className="text-xs text-faint">Toasts fire while OneKit is in the tray. A missed reminder is delivered once after the computer wakes.</p>
      </form>

      <div className="flex items-center justify-between">
        <h3 className="font-display text-2xl tracking-tight">Upcoming</h3>
        <button className={quiet} onClick={() => setIncludeDone((value) => !value)}>
          {includeDone ? "Hide finished" : "Show finished"}
        </button>
      </div>

      {items.length === 0 ? (
        <Empty title="Nothing waiting" body="Add a reminder, or give a task a due date. Tasks remind you at 9:00 that morning." />
      ) : (
        <ul className="grid gap-2">
          {items.map((item) => (
            <li key={item.id} className="flex flex-wrap items-center gap-3 rounded-2xl border border-line bg-raised px-4 py-3">
              <div className="min-w-0 flex-1">
                <div className="truncate text-sm font-medium">{item.title}</div>
                <div className="text-xs text-faint">
                  {formatWhen(item.dueAt)} · {statusLabel(item)}
                  {item.taskId ? " · from a task" : ""}
                </div>
                {item.body ? <div className="mt-1 truncate text-xs text-muted">{item.body}</div> : null}
              </div>
              {item.taskId ? (
                <span className="text-xs text-faint">Settings default</span>
              ) : item.status !== "done" ? (
                <select
                  className={`${field} w-32`}
                  value={item.delivery === "default" ? "desktop" : item.delivery}
                  onChange={(event) => {
                    void api.setReminderDelivery(item.id, event.target.value).then(load).catch((err: unknown) => toast(messageOf(err), "err"));
                  }}
                >
                  {deliveries.map((choice) => <option key={choice.id} value={choice.id}>{choice.label}</option>)}
                </select>
              ) : null}
              {item.status !== "done" ? (
                <>
                  <button className={quiet} onClick={() => void api.snoozeReminder(item.id, 10).then(load).catch((err: unknown) => toast(messageOf(err), "err"))}>Snooze 10 min</button>
                  <button className={quiet} onClick={() => void api.doneReminder(item.id).then(load).catch((err: unknown) => toast(messageOf(err), "err"))}>Done</button>
                </>
              ) : null}
              <button className="text-sm text-danger" onClick={() => void api.deleteReminder(item.id).then(load).catch((err: unknown) => toast(messageOf(err), "err"))}>Delete</button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
