import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useState } from "react";
import { Pin } from "lucide-react";
import type { ToolId } from "../catalog";
import { api, type HomeSnapshot } from "../lib/api";
import { extension, fileName, formatWhen, greeting, IMAGE_EXTS, messageOf } from "../lib/format";
import { useShell } from "../shell";
import { card, useFileDrop } from "../ui";

export function Home() {
  const { toast, go } = useShell();
  const [data, setData] = useState<HomeSnapshot | null>(null);
  const [error, setError] = useState("");

  const load = useCallback(async () => {
    try {
      setData(await api.home());
      setError("");
    } catch (err) {
      setError(messageOf(err));
    }
  }, []);

  useEffect(() => {
    const timer = window.setTimeout(() => {
      void load();
    }, 0);
    return () => window.clearTimeout(timer);
  }, [load]);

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

  const onDrop = useCallback(
    (paths: string[]) => {
      const images = paths.filter((path) => IMAGE_EXTS.includes(extension(path)));
      const pdfs = paths.filter((path) => extension(path) === "pdf");
      if (pdfs.length && images.length === 0) {
        go("pdf", pdfs);
        return;
      }
      if (images.length) {
        go(images.length === 1 ? "background" : "convert", images);
        return;
      }
      toast("Drop an image or a PDF.", "err");
    },
    [go, toast],
  );
  useFileDrop(onDrop);

  const hour = greeting();

  return (
    <div className="grid gap-5">
      <section className={`${card} overflow-hidden px-6 py-6`}>
        <p className="text-xs uppercase tracking-[0.18em] text-faint">On this computer</p>
        <h2 className="mt-2 font-display text-4xl tracking-tight">{hour}</h2>
        <p className="mt-2 max-w-xl text-sm leading-relaxed text-muted">
          OneKit keeps notes, tasks, and file tools local. Nothing here asks for an account, and nothing is sent away.
        </p>
        {data ? (
          <div className="mt-5 grid grid-cols-2 gap-3 md:grid-cols-4">
            <Stat label="Open tasks" value={data.openTasks} onClick={() => go("tasks")} />
            <Stat label="Notes" value={data.notesCount} onClick={() => go("notes")} />
            <Stat label="Reminders" value={data.reminders.length} onClick={() => go("reminders")} />
            <Stat label="Recent files" value={data.recentFiles.length} />
          </div>
        ) : null}
        {error ? <p className="mt-4 text-sm text-danger">{error}</p> : null}
      </section>

      <div className="grid gap-5 lg:grid-cols-2">
        <section className={`${card} p-5`}>
          <header className="mb-3 flex items-baseline justify-between">
            <h3 className="font-display text-2xl tracking-tight">Due today</h3>
            <button className="text-sm text-copper" onClick={() => go("tasks")}>Open tasks</button>
          </header>
          {data && data.todayTasks.length === 0 ? (
            <p className="text-sm text-muted">Nothing due today. The board is clear.</p>
          ) : null}
          <ul className="grid gap-2">
            {data?.todayTasks.map((task) => (
              <li key={task.id} className="flex items-center justify-between gap-3 rounded-2xl bg-sunken/70 px-3 py-2">
                <span className="truncate text-sm">{task.title}</span>
                <span className="shrink-0 text-xs uppercase tracking-wide text-faint">{task.priority}</span>
              </li>
            ))}
          </ul>
        </section>

        <section className={`${card} p-5`}>
          <header className="mb-3 flex items-baseline justify-between">
            <h3 className="font-display text-2xl tracking-tight">Pinned notes</h3>
            <button className="text-sm text-copper" onClick={() => go("notes")}>Open notes</button>
          </header>
          {data && data.pinnedNotes.length === 0 ? (
            <p className="text-sm text-muted">Pin a note and it will wait here.</p>
          ) : null}
          <ul className="grid gap-2">
            {data?.pinnedNotes.map((note) => (
              <li key={note.id}>
                <button className="flex w-full items-start gap-2 rounded-2xl px-2 py-2 text-left hover:bg-sunken" onClick={() => go("notes")}>
                  <Pin size={14} className="mt-1 text-copper" />
                  <span>
                    <span className="block text-sm font-medium">{note.title || "Untitled"}</span>
                    <span className="block truncate text-xs text-muted">{note.excerpt || "Empty note"}</span>
                  </span>
                </button>
              </li>
            ))}
          </ul>
        </section>
      </div>

      <section className={`${card} p-5`}>
        <header className="mb-3 flex items-baseline justify-between">
          <h3 className="font-display text-2xl tracking-tight">Reminders</h3>
          <button className="text-sm text-copper" onClick={() => go("reminders", undefined, "new")}>New reminder</button>
        </header>
        {data && data.reminders.length === 0 ? (
          <p className="text-sm text-muted">Nothing scheduled. A task with a due date shows up here at 9:00 that morning.</p>
        ) : null}
        <ul className="grid gap-2">
          {data?.reminders.map((item) => (
            <li key={item.id} className="flex items-center justify-between gap-3 rounded-2xl bg-sunken/70 px-3 py-2">
              <span className="min-w-0">
                <span className="block truncate text-sm">{item.title}</span>
                <span className="block text-xs text-faint">{formatWhen(item.dueAt)} · {item.status === "pending" ? "missed" : item.status}</span>
              </span>
              <button className="shrink-0 text-xs text-copper" onClick={() => go("reminders")}>Open</button>
            </li>
          ))}
        </ul>
      </section>

      <section className={`${card} p-5`}>
        <h3 className="font-display text-2xl tracking-tight">Recent files</h3>
        {data && data.recentFiles.length === 0 ? (
          <p className="mt-2 text-sm text-muted">Files you convert, cut out, or save will show up here.</p>
        ) : null}
        <ul className="mt-3 grid gap-2">
          {data?.recentFiles.map((file) => (
            <li key={file.path} className="flex items-center justify-between gap-3 rounded-2xl border border-line px-3 py-2">
              <button
                className="min-w-0 text-left"
                onClick={() => {
                  void navigator.clipboard.writeText(file.path).then(
                    () => toast("Path copied."),
                    () => toast(file.path),
                  );
                }}
              >
                <span className="block truncate text-sm">{file.label || fileName(file.path)}</span>
                <span className="block truncate text-xs text-faint">{file.path}</span>
              </button>
              <span className="shrink-0 text-xs text-muted">{formatWhen(file.openedAt)}</span>
            </li>
          ))}
        </ul>
      </section>

      <div className="grid grid-cols-2 gap-3 md:grid-cols-4">
        <Jump id="background" title="Cutout" body="Remove a background" go={go} />
        <Jump id="convert" title="Convert" body="PNG, JPEG, WebP…" go={go} />
        <Jump id="pdf" title="PDF" body="Merge or split" go={go} />
        <Jump id="qr" title="QR" body="Make or read" go={go} />
      </div>
    </div>
  );
}

function Stat({ label, value, onClick }: { label: string; value: number; onClick?: () => void }) {
  const Tag = onClick ? "button" : "div";
  return (
    <Tag className="rounded-2xl bg-sunken px-4 py-3 text-left" onClick={onClick}>
      <div className="font-display text-3xl tracking-tight">{value}</div>
      <div className="text-xs uppercase tracking-[0.14em] text-faint">{label}</div>
    </Tag>
  );
}

function Jump({ id, title, body, go }: { id: ToolId; title: string; body: string; go: (id: ToolId) => void }) {
  return (
    <button className={`${card} px-4 py-4 text-left transition hover:-translate-y-0.5`} onClick={() => go(id)}>
      <div className="font-medium">{title}</div>
      <div className="text-sm text-muted">{body}</div>
    </button>
  );
}
