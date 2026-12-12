import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useState } from "react";
import { api, filters, pickFiles, pickSave, type ModelStatus } from "../lib/api";
import { fileName, formatBytes, messageOf } from "../lib/format";
import { useShell } from "../shell";
import { Compare, Empty, primary, quiet, useFileDrop } from "../ui";

type Progress = { received: number; total: number | null };

export function Background({ inbox }: { inbox: string[] | null }) {
  const { toast, clearInbox } = useShell();
  const [status, setStatus] = useState<ModelStatus | null>(null);
  const [progress, setProgress] = useState<Progress | null>(null);
  const [busy, setBusy] = useState(false);
  const [input, setInput] = useState("");
  const [before, setBefore] = useState("");
  const [after, setAfter] = useState("");
  const [output, setOutput] = useState("");
  const [meta, setMeta] = useState("");

  useEffect(() => {
    void api.bgStatus().then(setStatus).catch(() => setStatus(null));
    let unlisten: (() => void) | undefined;
    let alive = true;
    void listen<Progress>("bg-download", (event) => {
      setProgress(event.payload);
    }).then((stop) => {
      if (alive) unlisten = stop;
      else stop();
    });
    return () => {
      alive = false;
      unlisten?.();
    };
  }, []);

  const run = useCallback(
    async (path: string) => {
      setBusy(true);
      setInput(path);
      setAfter("");
      setMeta("");
      try {
        const preview = await api.preview(path, 1400);
        setBefore(preview.dataUrl);
        const cutout = await api.bgRemove(path);
        setAfter(cutout.preview);
        setOutput(cutout.output);
        setMeta(`${cutout.width}×${cutout.height} · ${cutout.elapsedMs} ms`);
        setStatus(await api.bgStatus());
        setProgress(null);
        toast("Background removed.");
      } catch (err) {
        toast(messageOf(err), "err");
      } finally {
        setBusy(false);
      }
    },
    [toast],
  );

  const onDrop = useCallback(
    (paths: string[]) => {
      if (paths[0]) void run(paths[0]);
    },
    [run],
  );
  useFileDrop(onDrop);

  useEffect(() => {
    if (!inbox?.length) return;
    void run(inbox[0]);
    clearInbox();
  }, [inbox, run, clearInbox]);

  const save = async () => {
    if (!output) return;
    const dest = await pickSave(`${fileName(input).replace(/\.[^.]+$/, "")}-cutout.png`, [
      { name: "PNG", extensions: ["png"] },
    ]);
    if (!dest) return;
    try {
      await api.saveCopy(output, dest);
      toast("Saved the transparent PNG.");
    } catch (err) {
      toast(messageOf(err), "err");
    }
  };

  const ratio = progress?.total ? Math.min(100, Math.round((progress.received / progress.total) * 100)) : null;

  return (
    <div className="grid gap-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <p className="text-sm text-muted">
          {status?.ready
            ? `Model cached · ${formatBytes(status.bytes)}`
            : "U²-Net-p downloads once, about 4.4 MB, then stays in the app data folder."}
        </p>
        <div className="flex gap-2">
          <button
            className={quiet}
            disabled={busy}
            onClick={() => {
              void pickFiles(filters.images, false).then((paths) => {
                if (paths[0]) void run(paths[0]);
              });
            }}
          >
            Choose image
          </button>
          <button className={primary} disabled={!output || busy} onClick={() => void save()}>
            Save PNG
          </button>
        </div>
      </div>

      {progress ? (
        <div className="rounded-2xl border border-line bg-raised px-4 py-3">
          <div className="mb-2 flex justify-between text-xs text-muted">
            <span>Downloading the model</span>
            <span>{ratio === null ? formatBytes(progress.received) : `${ratio}%`}</span>
          </div>
          <div className="h-1.5 overflow-hidden rounded-full bg-sunken">
            <div className="h-full bg-copper transition-all" style={{ width: `${ratio ?? 12}%` }} />
          </div>
        </div>
      ) : null}

      {before && after ? (
        <div className="grid gap-3">
          <Compare before={before} after={after} />
          <p className="text-xs text-faint">
            Drag the divider. {meta} Fine hair and glass are softer with this small model than with a large one.
          </p>
        </div>
      ) : (
        <Empty
          title={busy ? "Working locally" : "Drop a photo"}
          body={
            busy
              ? "The first run downloads the model. After that, removal stays on this computer."
              : "OneKit writes a transparent PNG. Nothing is uploaded."
          }
        />
      )}
    </div>
  );
}
