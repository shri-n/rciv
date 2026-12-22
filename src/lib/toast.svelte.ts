export type ToastKind = "info" | "error" | "success";

export interface ToastItem {
  id: number;
  message: string;
  kind: ToastKind;
}

let nextId = 1;
export const toasts = $state<ToastItem[]>([]);

export function dismissToast(id: number) {
  const i = toasts.findIndex((t) => t.id === id);
  if (i >= 0) toasts.splice(i, 1);
}

export function toast(message: string, kind: ToastKind = "info", ms?: number) {
  const id = nextId++;
  toasts.push({ id, message, kind });
  const ttl = ms ?? (kind === "error" ? 6000 : 2800);
  setTimeout(() => dismissToast(id), ttl);
  return id;
}

export function toastError(e: unknown) {
  const message = e instanceof Error ? e.message : typeof e === "string" ? e : "Something went wrong.";
  toast(message, "error");
}
