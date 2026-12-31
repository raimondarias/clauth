import { isTauri, tauriClipboardCopy } from "./api";
import { toast } from "./toast";
import { translate } from "./i18n";

let clearTimer: ReturnType<typeof setTimeout> | null = null;
let clearAfterSeconds = 45;

export function setClipboardClearSeconds(seconds: number) {
  clearAfterSeconds = seconds;
}

export async function copyText(text: string, label?: string): Promise<boolean> {
  if (clearTimer) {
    clearTimeout(clearTimer);
    clearTimer = null;
  }
  try {
    if (isTauri) {
      // The backend owns the clear timer and also clears on lock and exit.
      await tauriClipboardCopy(text, clearAfterSeconds);
    } else {
      await navigator.clipboard.writeText(text);
      if (clearAfterSeconds > 0) {
        clearTimer = setTimeout(() => {
          void navigator.clipboard.writeText("").catch(() => {});
        }, clearAfterSeconds * 1000);
      }
    }
  } catch {
    // Fail loudly instead of reporting a copy that never happened.
    toast(translate("copy.failed"), "error");
    return false;
  }
  toast(label ?? translate("copy.copiedToClipboard"), "success");
  return true;
}
