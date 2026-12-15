import { createContext, useContext, type ReactNode } from "react";
import type { ToolId } from "./catalog";

export type ToastTone = "ok" | "err";

type ShellApi = {
  toast: (text: string, tone?: ToastTone) => void;
  go: (id: ToolId, paths?: string[], action?: string) => void;
  inbox: string[] | null;
  clearInbox: () => void;
  action: string | null;
  clearAction: () => void;
  entitled: boolean;
};

const ShellContext = createContext<ShellApi | null>(null);

export function ShellProvider({ value, children }: { value: ShellApi; children: ReactNode }) {
  return <ShellContext.Provider value={value}>{children}</ShellContext.Provider>;
}

export function useShell(): ShellApi {
  const value = useContext(ShellContext);
  if (!value) throw new Error("Shell is missing.");
  return value;
}
