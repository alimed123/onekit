import { useEffect, useState } from "react";
import { api, type LicenseView } from "../lib/api";
import { messageOf } from "../lib/format";
import { useShell } from "../shell";
import { field, primary, quiet } from "../ui";

export function License() {
  const { toast } = useShell();
  const [status, setStatus] = useState<LicenseView | null>(null);
  const [key, setKey] = useState("");
  const [checkout, setCheckout] = useState("");
  const [busy, setBusy] = useState("");

  const apply = (next: LicenseView) => {
    setStatus(next);
    setCheckout(next.checkoutUrl);
    window.dispatchEvent(new CustomEvent("onekit-license", { detail: next.unlocked }));
  };

  useEffect(() => {
    let alive = true;
    void api.license().then((next) => {
      if (!alive) return;
      setStatus(next);
      setCheckout(next.checkoutUrl);
    }).catch((err: unknown) => toast(messageOf(err), "err"));
    return () => {
      alive = false;
    };
  }, [toast]);

  const run = async (label: string, action: () => Promise<LicenseView | void>) => {
    setBusy(label);
    try {
      const next = await action();
      if (next) apply(next);
      if (label === "activate") toast("This device is activated.");
      if (label === "deactivate") toast("This device is deactivated.");
      if (label === "check") toast(next && "label" in next ? next.label : "License checked.");
    } catch (err) {
      toast(messageOf(err), "err");
    } finally {
      setBusy("");
    }
  };

  if (!status) return <p className="text-sm text-muted">Loading license…</p>;

  return (
    <div className="grid max-w-2xl gap-4">
      <section className="rounded-3xl border border-line bg-raised p-5">
        <p className="text-[11px] uppercase tracking-[0.16em] text-faint">Status</p>
        <h3 className="mt-1 font-display text-4xl tracking-tight">{status.label}</h3>
        <p className="mt-3 text-sm leading-relaxed text-muted">{status.detail}</p>
        {status.maskedKey ? <p className="mt-3 text-sm">Saved key {status.maskedKey}</p> : null}
      </section>

      <section className="grid gap-3 rounded-3xl border border-line bg-raised p-4">
        <h3 className="font-display text-2xl tracking-tight">License key</h3>
        <p className="text-sm text-muted">Paste the key from your receipt. OneKit checks it with Lemon Squeezy and remembers this device for offline use.</p>
        <textarea className={`${field} min-h-20`} value={key} placeholder="Paste a license key" onChange={(event) => setKey(event.target.value)} />
        <div className="flex flex-wrap gap-2">
          <button className={primary} disabled={busy !== "" || key.trim().length < 8} onClick={() => void run("activate", () => api.activateLicense(key.trim()))}>
            {busy === "activate" ? "Checking…" : "Activate this device"}
          </button>
          <button className={quiet} disabled={busy !== ""} onClick={() => void run("check", () => api.refreshLicense())}>
            {busy === "check" ? "Checking…" : "Check again"}
          </button>
          <button
            className={quiet}
            disabled={busy !== "" || !status.canDeactivate}
            onClick={() => void run("deactivate", () => api.deactivateLicense())}
          >
            Deactivate this device
          </button>
        </div>
      </section>

      <section className="grid gap-3 rounded-3xl border border-line bg-raised p-4">
        <h3 className="font-display text-2xl tracking-tight">Buy Pro</h3>
        <p className="text-sm text-muted">The checkout link is a placeholder until a store is connected. Free tools stay free, and a trial already includes Pro.</p>
        <input className={field} value={checkout} onChange={(event) => setCheckout(event.target.value)} />
        <div className="flex flex-wrap gap-2">
          <button className={primary} disabled={busy !== ""} onClick={() => void api.openCheckout().catch((err: unknown) => toast(messageOf(err), "err"))}>
            Buy Pro
          </button>
          <button
            className={quiet}
            disabled={busy !== "" || checkout === status.checkoutUrl}
            onClick={() => void run("checkout", () => api.setCheckout(checkout))}
          >
            Save link
          </button>
        </div>
      </section>
    </div>
  );
}
