import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";

export type NoteSummary = {
  id: string;
  folderId: string | null;
  title: string;
  excerpt: string;
  pinned: boolean;
  tags: string[];
  updatedAt: number;
};

export type Note = NoteSummary & {
  body: string;
  createdAt: number;
};

export type NoteDraft = {
  id?: string;
  folderId?: string | null;
  title: string;
  body: string;
  pinned?: boolean;
  tags?: string[];
};

export type Folder = { id: string; name: string; createdAt: number };

export type Project = { id: string; name: string; color: string; createdAt: number };

export type Task = {
  id: string;
  projectId: string | null;
  title: string;
  notes: string;
  status: "todo" | "doing" | "done" | string;
  priority: "low" | "normal" | "high" | "urgent" | string;
  dueDate: string | null;
  createdAt: number;
  updatedAt: number;
  completedAt: number | null;
};

export type TaskDraft = {
  id?: string;
  projectId?: string | null;
  title: string;
  notes?: string;
  status?: string;
  priority?: string;
  dueDate?: string | null;
};

export type RecentFile = { path: string; kind: string; label: string; openedAt: number };

export type HomeSnapshot = {
  pinnedNotes: NoteSummary[];
  todayTasks: Task[];
  recentFiles: RecentFile[];
  openTasks: number;
  notesCount: number;
};

export type ConvertedFile = {
  input: string;
  output: string;
  bytes: number;
  width: number;
  height: number;
  error: string | null;
};

export type Preview = {
  dataUrl: string;
  width: number;
  height: number;
  previewWidth: number;
  previewHeight: number;
};

export type PdfReport = { output: string; pages: number; bytes: number };

export type QrImage = { pngBase64: string; modules: number };

export type FileHash = { algo: string; hex: string; bytes: number };

export type TimeParts = {
  unixSeconds: number;
  unixMillis: number;
  isoUtc: string;
  rfc2822: string;
};

export type ColorValue = { hex: string; rgb: [number, number, number]; hsl: number[]; oklch: number[] };

export type UnitCategory = { id: string; label: string; units: { id: string; label: string }[] };

export type ModelStatus = { ready: boolean; bytes: number; path: string };

export type Cutout = {
  output: string;
  width: number;
  height: number;
  elapsedMs: number;
  preview: string;
};

export type FileFilter = { name: string; extensions: string[] };

const images: FileFilter[] = [
  { name: "Images", extensions: ["png", "jpg", "jpeg", "webp", "bmp", "gif", "ico"] },
];

export const filters = { images, pdf: [{ name: "PDF", extensions: ["pdf"] }] };

export function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  return invoke<T>(command, args);
}

export const api = {
  home: () => call<HomeSnapshot>("home_snapshot"),
  notes: (folderId?: string, query?: string, tag?: string) =>
    call<NoteSummary[]>("notes_list", { folderId: folderId ?? null, query: query ?? null, tag: tag ?? null }),
  note: (id: string) => call<Note>("notes_get", { id }),
  saveNote: (draft: NoteDraft) => call<Note>("notes_save", { draft }),
  deleteNote: (id: string) => call<void>("notes_delete", { id }),
  pinNote: (id: string, pinned: boolean) => call<void>("notes_set_pinned", { id, pinned }),
  folders: () => call<Folder[]>("folders_list"),
  createFolder: (name: string) => call<Folder>("folders_create", { name }),
  renameFolder: (id: string, name: string) => call<void>("folders_rename", { id, name }),
  deleteFolder: (id: string) => call<void>("folders_delete", { id }),
  tasks: (projectId?: string, status?: string, todayOnly = false) =>
    call<Task[]>("tasks_list", { projectId: projectId ?? null, status: status ?? null, todayOnly }),
  saveTask: (draft: TaskDraft) => call<Task>("tasks_save", { draft }),
  deleteTask: (id: string) => call<void>("tasks_delete", { id }),
  setTaskStatus: (id: string, status: string) => call<Task>("tasks_set_status", { id, status }),
  projects: () => call<Project[]>("projects_list"),
  createProject: (name: string, color: string) => call<Project>("projects_create", { name, color }),
  deleteProject: (id: string) => call<void>("projects_delete", { id }),
  touch: (path: string, kind: string, label: string) => call<void>("recent_touch", { path, kind, label }),
  convert: (request: {
    inputs: string[];
    outputDir: string;
    format: string;
    quality: number;
    maxWidth?: number | null;
    maxHeight?: number | null;
  }) => call<ConvertedFile[]>("convert_images", { request }),
  preview: (path: string, maxEdge = 900) => call<Preview>("image_preview", { path, maxEdge }),
  saveCopy: (from: string, to: string) => call<{ bytes: number }>("save_copy", { from, to }),
  pdfInfo: (path: string) => call<number>("pdf_info", { path }),
  pdfMerge: (inputs: string[], output: string) => call<PdfReport>("pdf_merge", { inputs, output }),
  pdfSplit: (input: string, outputDir: string, spec: string) =>
    call<PdfReport[]>("pdf_split", { input, outputDir, spec }),
  pdfFromImages: (inputs: string[], output: string, page: string) =>
    call<PdfReport>("pdf_from_images", { inputs, output, page }),
  qrGenerate: (text: string, size: number, foreground: string, background: string) =>
    call<QrImage>("qr_generate", { text, size, foreground, background }),
  qrRead: (path: string) => call<string[]>("qr_read", { path }),
  qrSave: (text: string, path: string, size: number, foreground: string, background: string) =>
    call<void>("qr_save", { text, path, size, foreground, background }),
  json: (text: string, pretty: boolean) => call<string>("dev_json", { text, pretty }),
  base64: (text: string, decode: boolean, urlSafe: boolean) => call<string>("dev_base64", { text, decode, urlSafe }),
  url: (text: string, decode: boolean) => call<string>("dev_url", { text, decode }),
  hash: (text: string, algo: string) => call<string>("dev_hash", { text, algo }),
  hashFile: (path: string, algo: string) => call<FileHash>("dev_hash_file", { path, algo }),
  uuid: (version: string, count: number) => call<string[]>("dev_uuid", { version, count }),
  time: (input: number | null) => call<TimeParts>("dev_time", { input }),
  color: (input: string) => call<ColorValue>("color_parse", { input }),
  palette: (path: string, count: number) => call<string[]>("color_palette", { path, count }),
  units: () => call<UnitCategory[]>("units_catalog"),
  convertUnit: (category: string, value: number, from: string, to: string) =>
    call<number>("units_convert", { category, value, from, to }),
  bgStatus: () => call<ModelStatus>("bg_status"),
  bgEnsure: () => call<ModelStatus>("bg_ensure_model"),
  bgRemove: (input: string, output?: string) => call<Cutout>("bg_remove", { input, output: output ?? null }),
};

export async function pickFiles(fileFilters: FileFilter[], multiple = true): Promise<string[]> {
  const selected = await open({ multiple, filters: fileFilters });
  if (!selected) return [];
  return Array.isArray(selected) ? selected : [selected];
}

export async function pickDir(): Promise<string | null> {
  const selected = await open({ directory: true, multiple: false });
  return typeof selected === "string" ? selected : null;
}

export async function pickSave(defaultPath: string, fileFilters: FileFilter[]): Promise<string | null> {
  const selected = await save({ defaultPath, filters: fileFilters });
  return selected ?? null;
}
