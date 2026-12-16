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

export type HomeReminder = {
  id: string;
  title: string;
  dueAt: number;
  status: string;
  repeatKind: string;
};

export type HomeSnapshot = {
  pinnedNotes: NoteSummary[];
  todayTasks: Task[];
  recentFiles: RecentFile[];
  reminders: HomeReminder[];
  openTasks: number;
  notesCount: number;
};

export type Settings = {
  launcherHotkey: string;
  clipboardHotkey: string;
  screenshotHotkey: string;
  ocrHotkey: string;
  launcherLabel: string;
  clipboardLabel: string;
  screenshotLabel: string;
  ocrLabel: string;
  keepInTray: boolean;
  launchAtStartup: boolean;
  clipboardPaused: boolean;
  clipboardCap: number;
  hotkeyError: string;
  updatesAuto: boolean;
  expanderPaused: boolean;
  reminderDelivery: string;
};

export type SettingsDraft = {
  launcherHotkey: string;
  clipboardHotkey: string;
  screenshotHotkey: string;
  ocrHotkey: string;
  keepInTray: boolean;
  launchAtStartup: boolean;
  clipboardPaused: boolean;
  clipboardCap: number;
  updatesAuto: boolean;
  expanderPaused: boolean;
  reminderDelivery: string;
};

export type LicenseView = {
  phase: string;
  label: string;
  detail: string;
  daysLeft: number;
  unlocked: boolean;
  checkoutUrl: string;
  maskedKey: string;
  canDeactivate: boolean;
};

export type OcrLanguage = { tag: string; name: string };

export type Snippet = {
  id: string;
  folder: string;
  trigger: string;
  replacement: string;
  enabled: boolean;
  updatedAt: number;
};

export type ClipItem = {
  id: string;
  kind: string;
  text: string | null;
  imagePath: string | null;
  pinned: boolean;
  createdAt: number;
  bytes: number;
  preview: string;
};

export type Reminder = {
  id: string;
  title: string;
  body: string;
  dueAt: number;
  repeatKind: string;
  repeatEvery: number;
  repeatUnit: string;
  taskId: string | null;
  status: string;
  snoozeUntil: number | null;
  delivery: string;
  createdAt: number;
  updatedAt: number;
};

export type ReminderDraft = {
  id?: string;
  title: string;
  body?: string;
  dueAt: number;
  repeatKind?: string;
  repeatEvery?: number;
  repeatUnit?: string;
  delivery?: string;
};

export type QuickValue = { kind: string; display: string; copy: string };

export type PasteResult = { copied: boolean; pasted: boolean; message: string };

export type WindowChoice = { title: string; app: string; width: number; height: number };

export type NavRequest = { tool: string; action: string; paths: string[] };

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
  settings: () => call<Settings>("settings_get"),
  saveSettings: (draft: SettingsDraft) => call<Settings>("settings_save", { draft }),
  suspendHotkeys: () => call<void>("hotkeys_suspend"),
  resumeHotkeys: () => call<void>("hotkeys_resume"),
  dismiss: () => call<void>("surface_dismiss"),
  navigate: (request: NavRequest) => call<void>("surface_navigate", { request }),
  quickEval: (input: string) => call<QuickValue | null>("quick_eval", { input }),
  quickCopy: (text: string) => call<void>("quick_copy", { text }),
  clips: (query = "") => call<ClipItem[]>("clipboard_list", { query }),
  pinClip: (id: string, pinned: boolean) => call<void>("clipboard_pin", { id, pinned }),
  deleteClip: (id: string) => call<void>("clipboard_delete", { id }),
  clearClips: () => call<void>("clipboard_clear"),
  clipPreview: (id: string) => call<string>("clipboard_preview", { id }),
  pasteClip: (id: string) => call<PasteResult>("clipboard_paste", { id }),
  openClipboard: () => call<void>("open_clipboard_window"),
  reminders: (includeDone = false) => call<Reminder[]>("reminders_list", { includeDone }),
  saveReminder: (draft: ReminderDraft) => call<Reminder>("reminders_save", { draft }),
  snoozeReminder: (id: string, minutes: number) => call<Reminder>("reminders_snooze", { id, minutes }),
  doneReminder: (id: string) => call<void>("reminders_done", { id }),
  deleteReminder: (id: string) => call<void>("reminders_delete", { id }),
  setReminderDelivery: (id: string, delivery: string) => call<Reminder>("reminders_set_delivery", { id, delivery }),
  slackStatus: () => call<{ configured: boolean }>("slack_status"),
  slackSave: (webhook: string) => call<{ configured: boolean }>("slack_save", { webhook }),
  slackClear: () => call<{ configured: boolean }>("slack_clear"),
  slackTest: () => call<void>("slack_test"),
  slackHelp: () => call<void>("slack_open_help"),
  beginCapture: () => call<void>("begin_capture"),
  license: () => call<LicenseView>("license_status"),
  activateLicense: (key: string) => call<LicenseView>("license_activate", { key }),
  deactivateLicense: () => call<LicenseView>("license_deactivate"),
  refreshLicense: () => call<LicenseView>("license_refresh"),
  setCheckout: (url: string) => call<LicenseView>("license_set_checkout", { url }),
  openCheckout: () => call<void>("license_open_checkout"),
  ocrLanguages: () => call<OcrLanguage[]>("ocr_languages"),
  setOcrLanguage: (tag: string) => call<void>("ocr_set_language", { tag }),
  beginOcr: () => call<void>("begin_ocr"),
  ocrRegion: (request: {
    path: string;
    x: number;
    y: number;
    width: number;
    height: number;
    viewWidth: number;
    viewHeight: number;
  }) => call<string>("ocr_region", { request }),
  ocrFile: (path: string) => call<string>("ocr_file", { path }),
  ocrClipboard: () => call<string>("ocr_clipboard"),
  snippets: () => call<Snippet[]>("snippets_list"),
  saveSnippet: (draft: {
    id?: string | null;
    folder: string;
    trigger: string;
    replacement: string;
    enabled: boolean;
  }) => call<Snippet>("snippets_save", { draft }),
  deleteSnippet: (id: string) => call<void>("snippets_delete", { id }),
  cancelCapture: () => call<void>("cancel_capture"),
  captureRegion: (request: {
    path: string;
    x: number;
    y: number;
    width: number;
    height: number;
    viewWidth: number;
    viewHeight: number;
  }) => call<string>("capture_region", { request }),
  windows: () => call<WindowChoice[]>("capture_window_list"),
  captureWindow: (title: string, appName: string) => call<string>("capture_window", { title, appName }),
  imageUrl: (path: string) => call<string>("read_image_url", { path }),
  annotateEffect: (request: {
    path: string;
    op: string;
    x: number;
    y: number;
    width: number;
    height: number;
    amount: number;
  }) => call<string>("annotate_effect", { request }),
  annotateExport: (request: { pngBase64: string; dest: string; format: string }) =>
    call<string>("annotate_export", { request }),
  annotateStage: (pngBase64: string) => call<string>("annotate_stage", { pngBase64 }),
  annotateCopy: (pngBase64: string) => call<void>("annotate_copy", { pngBase64 }),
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
