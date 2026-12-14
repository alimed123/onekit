import { marked } from "marked";
import { useCallback, useEffect, useRef, useState } from "react";
import { Pin, PinOff } from "lucide-react";
import { api, type Folder, type Note } from "../lib/api";
import { formatWhen, messageOf } from "../lib/format";
import { useShell } from "../shell";
import { Empty, field, primary, quiet } from "../ui";

marked.setOptions({ gfm: true, breaks: true });

export function Notes() {
  const { toast, action, clearAction } = useShell();
  const [folders, setFolders] = useState<Folder[]>([]);
  const [folderId, setFolderId] = useState("");
  const [query, setQuery] = useState("");
  const [tag, setTag] = useState("");
  const [list, setList] = useState<Awaited<ReturnType<typeof api.notes>>>([]);
  const [note, setNote] = useState<Note | null>(null);
  const noteRef = useRef<Note | null>(null);
  noteRef.current = note;
  const [title, setTitle] = useState("");
  const [body, setBody] = useState("");
  const [tags, setTags] = useState("");
  const [status, setStatus] = useState("Ready");
  const [folderName, setFolderName] = useState("");

  const refresh = useCallback(async () => {
    try {
      const [nextFolders, nextNotes] = await Promise.all([
        api.folders(),
        api.notes(folderId || undefined, query, tag),
      ]);
      setFolders(nextFolders);
      setList(nextNotes);
    } catch (err) {
      toast(messageOf(err), "err");
    }
  }, [folderId, query, tag, toast]);

  useEffect(() => {
    const timer = window.setTimeout(() => {
      void refresh();
    }, 0);
    return () => window.clearTimeout(timer);
  }, [refresh]);

  const open = async (id: string) => {
    try {
      const loaded = await api.note(id);
      setNote(loaded);
      setTitle(loaded.title);
      setBody(loaded.body);
      setTags(loaded.tags.join(", "));
      setStatus(`Saved ${formatWhen(loaded.updatedAt)}`);
    } catch (err) {
      toast(messageOf(err), "err");
    }
  };

  const save = useCallback(async (draftTitle: string, draftBody: string, draftTags: string, current: Note | null) => {
    setStatus("Saving…");
    try {
      const saved = await api.saveNote({
        id: current?.id,
        folderId: current?.folderId ?? (folderId || null),
        title: draftTitle,
        body: draftBody,
        pinned: current?.pinned ?? false,
        tags: draftTags.split(",").map((item) => item.trim()).filter(Boolean),
      });
      setNote(saved);
      setStatus(`Saved ${formatWhen(saved.updatedAt)}`);
      setList(await api.notes(folderId || undefined, query, tag));
    } catch (err) {
      setStatus("Not saved");
      toast(messageOf(err), "err");
    }
  }, [folderId, query, tag, toast]);

  useEffect(() => {
    if (!noteRef.current && !title && !body) return;
    const timer = window.setTimeout(() => {
      void save(title, body, tags, noteRef.current);
    }, 500);
    return () => window.clearTimeout(timer);
  }, [title, body, tags, save]);

  const create = () => {
    setNote(null);
    setTitle("");
    setBody("");
    setTags("");
    setStatus("New note");
  };

  useEffect(() => {
    if (action !== "new") return;
    clearAction();
    setNote(null);
    setTitle("");
    setBody("");
    setTags("");
    setStatus("New note");
  }, [action, clearAction]);

  const html = marked.parse(body || "_Nothing written yet._") as string;

  return (
    <div className="grid min-h-[560px] gap-3 lg:grid-cols-[180px_240px_1fr]">
      <aside className="rounded-3xl border border-line bg-raised p-3">
        <button className={`mb-1 w-full rounded-xl px-2 py-1.5 text-left text-sm ${folderId === "" ? "bg-sunken" : ""}`} onClick={() => setFolderId("")}>
          All notes
        </button>
        {folders.map((folder) => (
          <button key={folder.id} className={`w-full rounded-xl px-2 py-1.5 text-left text-sm ${folderId === folder.id ? "bg-sunken" : ""}`} onClick={() => setFolderId(folder.id)}>
            {folder.name}
          </button>
        ))}
        <form
          className="mt-3 flex gap-1"
          onSubmit={(event) => {
            event.preventDefault();
            if (!folderName.trim()) return;
            void api.createFolder(folderName.trim()).then(() => {
              setFolderName("");
              return refresh();
            }).catch((err: unknown) => toast(messageOf(err), "err"));
          }}
        >
          <input className={field} placeholder="New folder" value={folderName} onChange={(event) => setFolderName(event.target.value)} />
        </form>
      </aside>

      <section className="rounded-3xl border border-line bg-raised p-3">
        <div className="mb-2 flex gap-2">
          <input className={field} placeholder="Search" value={query} onChange={(event) => setQuery(event.target.value)} />
          <button className={primary} onClick={create}>New</button>
        </div>
        <input className={`${field} mb-2`} placeholder="Tag" value={tag} onChange={(event) => setTag(event.target.value)} />
        <ul className="grid max-h-[480px] gap-1 overflow-auto app-scroll">
          {list.map((item) => (
            <li key={item.id}>
              <button className={`w-full rounded-2xl px-2 py-2 text-left ${note?.id === item.id ? "bg-sunken" : "hover:bg-sunken/70"}`} onClick={() => void open(item.id)}>
                <div className="truncate text-sm font-medium">{item.title || "Untitled"}</div>
                <div className="truncate text-xs text-faint">{item.excerpt || "Empty"}</div>
              </button>
            </li>
          ))}
          {list.length === 0 ? <li className="px-2 py-6 text-sm text-muted">No notes in this view.</li> : null}
        </ul>
      </section>

      <section className="grid grid-rows-[auto_1fr] gap-3">
        {!note && !title && !body ? (
          <Empty title="A quiet page" body="Notes autosave into a local SQLite file. Folders and tags stay on this computer." action={<button className={primary} onClick={create}>Start a note</button>} />
        ) : (
          <>
            <div className="flex flex-wrap items-center gap-2">
              <input className={`${field} min-w-48 flex-1 font-display text-xl`} placeholder="Title" value={title} onChange={(event) => setTitle(event.target.value)} />
              <input className={`${field} w-40`} placeholder="tags, comma separated" value={tags} onChange={(event) => setTags(event.target.value)} />
              <button
                className={quiet}
                disabled={!note}
                onClick={() => {
                  if (!note) return;
                  void api.pinNote(note.id, !note.pinned).then(() => open(note.id)).catch((err: unknown) => toast(messageOf(err), "err"));
                }}
              >
                {note?.pinned ? <PinOff size={14} /> : <Pin size={14} />}
                {note?.pinned ? "Unpin" : "Pin"}
              </button>
              <button
                className={quiet}
                disabled={!note}
                onClick={() => {
                  if (!note) return;
                  void api.deleteNote(note.id).then(() => {
                    create();
                    return refresh();
                  }).catch((err: unknown) => toast(messageOf(err), "err"));
                }}
              >
                Delete
              </button>
              <span className="text-xs text-faint">{status}</span>
            </div>
            <div className="grid gap-3 md:grid-cols-2">
              <textarea className={`${field} min-h-80 resize-none font-mono text-[13px] leading-relaxed`} placeholder="Write in markdown" value={body} onChange={(event) => setBody(event.target.value)} />
              <article className="md min-h-80 overflow-auto rounded-2xl border border-line bg-raised px-4 py-3 text-sm app-scroll" dangerouslySetInnerHTML={{ __html: html }} />
            </div>
          </>
        )}
      </section>
    </div>
  );
}
