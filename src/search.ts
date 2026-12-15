import { Camera, ListTodo, NotebookPen, ScanText, type LucideIcon } from "lucide-react";
import { tools, type ToolId } from "./catalog";

export type Jump = {
  id: string;
  label: string;
  blurb: string;
  shortcut?: string;
  icon: LucideIcon;
  tool?: ToolId;
  action?: string;
  capture?: boolean;
  ocr?: boolean;
};

export function jumps(): Jump[] {
  const fromTools: Jump[] = tools.map((tool) => ({
    id: `tool-${tool.id}`,
    label: tool.label,
    blurb: tool.blurb,
    shortcut: tool.shortcut ? `Ctrl ${tool.shortcut}` : undefined,
    icon: tool.icon,
    tool: tool.id,
  }));
  const actions: Jump[] = [
    {
      id: "new-note",
      label: "New note",
      blurb: "Open a blank page in the notebook",
      icon: NotebookPen,
      tool: "notes",
      action: "new",
    },
    {
      id: "new-task",
      label: "New task",
      blurb: "Focus the task composer",
      icon: ListTodo,
      tool: "tasks",
      action: "new",
    },
    {
      id: "new-reminder",
      label: "New reminder",
      blurb: "Set a time, then daily, weekly, or a custom repeat",
      icon: tools.find((tool) => tool.id === "reminders")!.icon,
      tool: "reminders",
      action: "new",
    },
    {
      id: "shot",
      label: "Take screenshot",
      blurb: "Region, window, or the full screen",
      icon: Camera,
      capture: true,
    },
    {
      id: "ocr-screen",
      label: "OCR",
      blurb: "ocr — drag a region and copy the text",
      icon: ScanText,
      ocr: true,
    },
  ];
  return [...actions, ...fromTools];
}

export function filterJumps(query: string): Jump[] {
  const needle = query.trim().toLowerCase();
  if (!needle) return jumps();
  return jumps().filter((jump) => `${jump.label} ${jump.blurb}`.toLowerCase().includes(needle));
}
