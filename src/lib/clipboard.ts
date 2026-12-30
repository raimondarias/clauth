import { isTauri } from "./api";
import { toast } from "./toast";

let clearTimer: ReturnType<typeof setTimeout> | null = null;
let lastCopied = "";
let clearAfterSeconds = 45;

export function setClipboardClearSeconds(seconds: number) {
  clearAfterSeconds = seconds;
}

export async function copyText(text: string, label = "Copied to clipboard"): Promise<void> {
  if (clearTimer) {
    clearTimeout(clearTimer);
    clearTimer = null;
  }
  try {
    if (isTauri) {
      const { writeText } = await import("@tauri-apps/plugin-clipboard-manager");
      await writeText(text);
    } else {
      await navigator.clipboard.writeText(text);
    }
  } catch {
    // Permission denied / no clipboard access: fail loudly instead of
    // reporting a successful copy that never happened.
    toast("Could not copy to clipboard", "error");
    return;
  }
  lastCopied = text;
  toast(label, "success");
  if (clearAfterSeconds > 0) {
    clearTimer = setTimeout(() => {
      void clearClipboardIfStillOurs();
    }, clearAfterSeconds * 1000);
  }
}

async function clearClipboardIfStillOurs() {
  try {
    let current: string | null = null;
    if (isTauri) {
      const { readText } = await import("@tauri-apps/plugin-clipboard-manager");
      current = await readText();
    } else if (navigator.clipboard.readText) {
      current = await navigator.clipboard.readText();
    }
    // Only clear if the user has not copied something else in the meantime.
    if (current === null || current === lastCopied) {
      if (isTauri) {
        const { writeText } = await import("@tauri-apps/plugin-clipboard-manager");
        await writeText("");
      } else {
        await navigator.clipboard.writeText("");
      }
      lastCopied = "";
    }
  } catch {
    // Clipboard read requires permission in some WebViews; clearing is
    // best-effort and must never surface as an error.
  }
}
