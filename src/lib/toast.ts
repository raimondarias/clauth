import { reactive } from "vue";

export interface ToastItem {
  id: number;
  message: string;
  kind: "success" | "error" | "info";
}

export const toasts = reactive<ToastItem[]>([]);

let nextId = 1;

export function toast(message: string, kind: ToastItem["kind"] = "info") {
  const id = nextId++;
  toasts.push({ id, message, kind });
  setTimeout(() => dismissToast(id), 3400);
}

export function dismissToast(id: number) {
  const index = toasts.findIndex((t) => t.id === id);
  if (index >= 0) toasts.splice(index, 1);
}
