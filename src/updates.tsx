import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { useEffect, useState } from "react";
import { primary, quiet } from "./ui";

const SIX_HOURS = 6 * 60 * 60 * 1000;
const LATER_KEY = "onekit-update-later";

type Report = (text: string, tone?: "ok" | "err") => void;

let request: ((manual: boolean) => void) | null = null;

export function requestUpdateCheck() {
  request?.(true);
}

function inDesktop() {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export function UpdateBanner({ auto, toast }: { auto: boolean; toast: Report }) {
  const [offer, setOffer] = useState<Update | null>(null);
  const [progress, setProgress] = useState<number | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    let alive = true;
    let timer = 0;

    const look = async (manual: boolean) => {
      if (!inDesktop()) {
        if (manual) toast("Update checks run in the installed app.", "err");
        return;
      }
      try {
        const update = await check();
        if (!alive) {
          await update?.close();
          return;
        }
        if (!update) {
          if (manual) toast("OneKit is up to date.");
          return;
        }
        const deferred = localStorage.getItem(LATER_KEY) === update.version;
        if (!manual && deferred) {
          await update.close();
          return;
        }
        setOffer((current) => {
          void current?.close();
          return update;
        });
        setProgress(null);
      } catch (err) {
        if (manual) toast(err instanceof Error ? err.message : "Could not check for updates.", "err");
      }
    };

    request = (manual) => {
      void look(manual);
    };
    if (auto) {
      void look(false);
      timer = window.setInterval(() => void look(false), SIX_HOURS);
    }
    return () => {
      alive = false;
      request = null;
      window.clearInterval(timer);
    };
  }, [auto, toast]);

  const later = () => {
    if (offer) localStorage.setItem(LATER_KEY, offer.version);
    void offer?.close();
    setOffer(null);
    setProgress(null);
  };

  const install = async () => {
    if (!offer) return;
    setBusy(true);
    setProgress(0);
    let downloaded = 0;
    let total = 0;
    try {
      await offer.downloadAndInstall((event) => {
        if (event.event === "Started") {
          total = event.data.contentLength ?? 0;
          downloaded = 0;
          setProgress(total > 0 ? 0 : null);
        }
        if (event.event === "Progress") {
          downloaded += event.data.chunkLength;
          if (total > 0) setProgress(Math.min(100, Math.round((downloaded / total) * 100)));
        }
        if (event.event === "Finished") setProgress(100);
      });
      await relaunch();
    } catch (err) {
      setBusy(false);
      toast(err instanceof Error ? err.message : "The update did not finish.", "err");
    }
  };

  if (!offer) return null;

  return (
    <div className="mx-7 mt-4 rounded-3xl border border-line bg-raised px-4 py-3 shadow-[var(--shadow)]">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div className="min-w-0 flex-1">
          <p className="text-sm font-medium">OneKit {offer.version} is ready</p>
          <p className="mt-1 text-xs text-faint">You can keep working. Nothing installs until you choose Update now.</p>
          {offer.body ? (
            <pre className="mt-2 max-h-24 overflow-auto whitespace-pre-wrap font-sans text-sm text-muted">{offer.body}</pre>
          ) : null}
        </div>
        <div className="flex gap-2">
          <button className={quiet} disabled={busy} onClick={later}>Later</button>
          <button className={primary} disabled={busy} onClick={() => void install()}>{busy ? "Installing…" : "Update now"}</button>
        </div>
      </div>
      {progress !== null ? (
        <div className="mt-3 h-1.5 overflow-hidden rounded-full bg-sunken">
          <div className="h-full bg-copper" style={{ width: `${progress}%` }} />
        </div>
      ) : null}
    </div>
  );
}
