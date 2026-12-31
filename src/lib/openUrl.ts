import { isTauri } from "./api";
import { toast } from "./toast";
import { translate } from "./i18n";

/** Opens a stored website in the system browser. Only http(s) is allowed. */
export async function openWebsite(raw: string): Promise<void> {
  try {
    const url = new URL(/^[a-z][a-z0-9+.-]*:\/\//i.test(raw) ? raw : `https://${raw}`);
    if (url.protocol !== "https:" && url.protocol !== "http:") throw new Error("unsupported");
    if (isTauri) {
      const { openUrl } = await import("@tauri-apps/plugin-opener");
      await openUrl(url.href);
    } else {
      window.open(url.href, "_blank", "noopener,noreferrer");
    }
  } catch {
    toast(translate("errors.couldNotOpenAddress"), "error");
  }
}
