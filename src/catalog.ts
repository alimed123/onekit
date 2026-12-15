import type { LucideIcon } from "lucide-react";
import {
  Bell,
  Braces,
  Clipboard,
  Eraser,
  FileStack,
  Home,
  Images,
  KeyRound,
  ListTodo,
  NotebookPen,
  Palette,
  QrCode,
  Ruler,
  ScanText,
  Settings,
  TextQuote,
  Timer,
} from "lucide-react";

export type ToolId =
  | "home"
  | "background"
  | "convert"
  | "notes"
  | "tasks"
  | "pdf"
  | "qr"
  | "dev"
  | "color"
  | "units"
  | "focus"
  | "reminders"
  | "clipboard"
  | "ocr"
  | "snippets"
  | "license"
  | "settings";

export type Tool = {
  id: ToolId;
  label: string;
  title: string;
  blurb: string;
  icon: LucideIcon;
  shortcut?: string;
  pro?: boolean;
  group: "Workspace" | "Image" | "Organize" | "Documents" | "Developer";
};

export const tools: Tool[] = [
  { id: "home", label: "Home", title: "Today", blurb: "Notes, tasks, reminders, and files you touched on this computer.", icon: Home, shortcut: "1", group: "Workspace" },
  { id: "reminders", label: "Reminders", title: "Reminders", blurb: "A time, a repeat, and a toast that still fires from the tray.", icon: Bell, group: "Workspace" },
  { id: "clipboard", label: "Clipboard", title: "Clipboard", blurb: "Recent text and images, with search, pins, and a privacy pause.", icon: Clipboard, group: "Workspace" },
  { id: "snippets", label: "Snippets", title: "Snippets", blurb: "Type a short trigger, such as ;addr, and OneKit expands it.", icon: TextQuote, pro: true, group: "Workspace" },
  { id: "license", label: "License", title: "License", blurb: "Trial, Pro, or a license key for this device.", icon: KeyRound, group: "Workspace" },
  { id: "settings", label: "Settings", title: "Settings", blurb: "Shortcuts, updates, the tray, and whether OneKit starts with Windows.", icon: Settings, group: "Workspace" },
  { id: "background", label: "Cutout", title: "Cutout", blurb: "Lift a subject off its background. The model stays on this machine.", icon: Eraser, shortcut: "2", group: "Image" },
  { id: "convert", label: "Convert", title: "Convert", blurb: "Resize and re-encode images. EXIF is stripped on the way out.", icon: Images, shortcut: "3", group: "Image" },
  { id: "color", label: "Color", title: "Color", blurb: "Translate hex, RGB, HSL, and OKLCH, or sample a palette.", icon: Palette, shortcut: "9", group: "Image" },
  { id: "ocr", label: "OCR", title: "OCR", blurb: "Read text from a picture or a region of the screen. It stays on this computer.", icon: ScanText, pro: true, group: "Image" },
  { id: "notes", label: "Notes", title: "Notes", blurb: "A markdown notebook with folders, tags, and search.", icon: NotebookPen, shortcut: "4", group: "Organize" },
  { id: "tasks", label: "Tasks", title: "Tasks", blurb: "Due dates, priorities, and a board you can drag with the pointer.", icon: ListTodo, shortcut: "5", group: "Organize" },
  { id: "focus", label: "Focus", title: "Focus", blurb: "A quiet timer. It never leaves this window.", icon: Timer, group: "Organize" },
  { id: "pdf", label: "PDF", title: "PDF", blurb: "Merge, split, or turn images into a PDF.", icon: FileStack, shortcut: "6", group: "Documents" },
  { id: "qr", label: "QR", title: "QR", blurb: "Draw a code or read one from a picture.", icon: QrCode, shortcut: "7", group: "Documents" },
  { id: "dev", label: "Utilities", title: "Utilities", blurb: "JSON, Base64, URLs, hashes, UUIDs, and timestamps.", icon: Braces, shortcut: "8", group: "Developer" },
  { id: "units", label: "Units", title: "Units", blurb: "Length, mass, temperature, data, and time.", icon: Ruler, shortcut: "0", group: "Developer" },
];

export const shortcutMap: Record<string, ToolId> = Object.fromEntries(
  tools.filter((tool) => tool.shortcut).map((tool) => [tool.shortcut as string, tool.id]),
);

export function toolById(id: ToolId): Tool {
  return tools.find((tool) => tool.id === id) ?? tools[0];
}

export function isToolId(value: string): value is ToolId {
  return tools.some((tool) => tool.id === value);
}
