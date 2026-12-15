import { useEffect, useState } from "react";
import { api, type Snippet } from "../lib/api";
import { messageOf } from "../lib/format";
import { useShell } from "../shell";
import { field, primary, quiet } from "../ui";

const empty = { id: "", folder: "", trigger: "", replacement: "", enabled: true };

export function Snippets() {
  const { toast, entitled, go } = useShell();
  const [items, setItems] = useState<Snippet[]>([]);
  const [draft, setDraft] = useState(empty);
  const [busy, setBusy] = useState(false);

  const load = () => {
    void api.snippets().then(setItems).catch((err: unknown) => toast(messageOf(err), "err"));
  };

  useEffect(load, [toast]);

  const save = async () => {
    if (!entitled) {
      go("license");
      return;
    }
    setBusy(true);
    try {
      await api.saveSnippet({
        id: draft.id || null,
        folder: draft.folder,
        trigger: draft.trigger,
        replacement: draft.replacement,
        enabled: draft.enabled,
      });
      setDraft(empty);
      load();
      toast("Snippet saved.");
    } catch (err) {
      toast(messageOf(err), "err");
    } finally {
      setBusy(false);
    }
  };

  const remove = async (id: string) => {
    if (!entitled) {
      go("license");
      return;
    }
    try {
      await api.deleteSnippet(id);
      if (draft.id === id) setDraft(empty);
      load();
    } catch (err) {
      toast(messageOf(err), "err");
    }
  };

  return (
    <div className="grid max-w-3xl gap-4">
      {entitled ? null : (
        <div className="flex flex-wrap items-center justify-between gap-3 rounded-3xl border border-line bg-raised px-4 py-3">
          <div>
            <p className="text-sm font-medium">Pro · locked</p>
            <p className="text-sm text-muted">You can read snippets. Expanding and editing them is included in the trial and in Pro.</p>
          </div>
          <button className={quiet} onClick={() => go("license")}>View license</button>
        </div>
      )}
      <section className="grid gap-3 rounded-3xl border border-line bg-raised p-4">
        <h3 className="font-display text-2xl tracking-tight">{draft.id ? "Edit snippet" : "New snippet"}</h3>
        <p className="text-sm text-muted">
          Variables: {"{date}"}, {"{time}"}, {"{clipboard}"}, {"{cursor}"}. Pause from the tray menu when you are typing a password. On macOS, OneKit also skips secure input fields once Accessibility is allowed.
        </p>
        <div className="grid gap-3 sm:grid-cols-2">
          <label className="grid gap-1 text-sm">
            Trigger
            <input className={field} value={draft.trigger} placeholder=";addr" disabled={!entitled} onChange={(event) => setDraft({ ...draft, trigger: event.target.value })} />
          </label>
          <label className="grid gap-1 text-sm">
            Folder
            <input className={field} value={draft.folder} placeholder="Work" disabled={!entitled} onChange={(event) => setDraft({ ...draft, folder: event.target.value })} />
          </label>
        </div>
        <label className="grid gap-1 text-sm">
          Replacement
          <textarea className={`${field} min-h-28`} value={draft.replacement} disabled={!entitled} onChange={(event) => setDraft({ ...draft, replacement: event.target.value })} />
        </label>
        <label className="flex items-center gap-2 text-sm">
          <input type="checkbox" checked={draft.enabled} disabled={!entitled} onChange={(event) => setDraft({ ...draft, enabled: event.target.checked })} />
          Enabled
        </label>
        <div className="flex gap-2">
          <button className={primary} disabled={!entitled || busy} onClick={() => void save()}>{busy ? "Saving…" : "Save snippet"}</button>
          {draft.id ? <button className={quiet} onClick={() => setDraft(empty)}>Cancel</button> : null}
        </div>
      </section>
      <ul className="grid gap-2">
        {items.map((item) => (
          <li key={item.id} className="rounded-3xl border border-line bg-raised px-4 py-3">
            <div className="flex items-start justify-between gap-3">
              <div className="min-w-0">
                <p className="font-mono text-sm">{item.trigger}</p>
                <p className="mt-1 whitespace-pre-wrap text-sm text-muted">{item.replacement}</p>
                <p className="mt-1 text-xs text-faint">{item.folder || "No folder"} · {item.enabled ? "Enabled" : "Off"}</p>
              </div>
              <div className="flex gap-2">
                <button className={quiet} onClick={() => setDraft({ id: item.id, folder: item.folder, trigger: item.trigger, replacement: item.replacement, enabled: item.enabled })}>Edit</button>
                <button className={quiet} disabled={!entitled} onClick={() => void remove(item.id)}>Delete</button>
              </div>
            </div>
          </li>
        ))}
        {items.length === 0 ? <li className="text-sm text-muted">No snippets yet.</li> : null}
      </ul>
    </div>
  );
}
