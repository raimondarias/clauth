import { defineStore } from "pinia";
import { ref, watch } from "vue";
import { setClipboardClearSeconds } from "@/lib/clipboard";
import { isTauri, tauriSetCloseToTray } from "@/lib/api";
import { applyLocale } from "@/lib/i18n";

const STORAGE_KEY = "clauth.settings.v1";

interface Settings {
  /** Minutes of inactivity before auto-lock. 0 = never (not recommended). */
  autoLockMinutes: number;
  /** Seconds before copied secrets are cleared from the clipboard. 0 = never. */
  clipboardClearSeconds: number;
  /** Order of the vault list. */
  sort: "name" | "updated";
  /** Keep running in the menu bar / tray when the window is closed. */
  closeToTray: boolean;
  /** Look for a new version when the app starts. */
  checkUpdates: boolean;
  /** Interface language code, or "auto" to follow the system language. */
  language: string;
}

const DEFAULTS: Settings = {
  autoLockMinutes: 5,
  clipboardClearSeconds: 45,
  sort: "name",
  closeToTray: false,
  checkUpdates: true,
  language: "auto",
};

function load(): Settings {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (raw) return { ...DEFAULTS, ...JSON.parse(raw) };
  } catch {
    /* ignore */
  }
  return { ...DEFAULTS };
}

export const useSettingsStore = defineStore("settings", () => {
  const initial = load();
  const autoLockMinutes = ref(initial.autoLockMinutes);
  const clipboardClearSeconds = ref(initial.clipboardClearSeconds);
  const sort = ref<Settings["sort"]>(initial.sort);

  const closeToTray = ref(initial.closeToTray);
  const checkUpdates = ref(initial.checkUpdates);
  const language = ref(initial.language);

  setClipboardClearSeconds(clipboardClearSeconds.value);

  // Also sets <html lang> and dir before the first frame.
  watch(language, (value) => applyLocale(value), { immediate: true });

  // The backend starts with it off, so apply the stored choice right away.
  watch(
    closeToTray,
    (enabled) => {
      if (isTauri) void tauriSetCloseToTray(enabled).catch(() => {});
    },
    { immediate: true },
  );

  watch(
    [autoLockMinutes, clipboardClearSeconds, sort, closeToTray, checkUpdates, language],
    () => {
      try {
        localStorage.setItem(
          STORAGE_KEY,
          JSON.stringify({
            autoLockMinutes: autoLockMinutes.value,
            clipboardClearSeconds: clipboardClearSeconds.value,
            sort: sort.value,
            closeToTray: closeToTray.value,
            checkUpdates: checkUpdates.value,
            language: language.value,
          }),
        );
      } catch {
        /* storage unavailable */
      }
      setClipboardClearSeconds(clipboardClearSeconds.value);
    },
    { immediate: true },
  );

  return { autoLockMinutes, clipboardClearSeconds, sort, closeToTray, checkUpdates, language };
});
