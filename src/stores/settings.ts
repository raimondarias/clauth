import { defineStore } from "pinia";
import { ref, watch } from "vue";
import { setClipboardClearSeconds } from "@/lib/clipboard";

const STORAGE_KEY = "clauth.settings.v1";

interface Settings {
  /** Minutes of inactivity before auto-lock. 0 = never (not recommended). */
  autoLockMinutes: number;
  /** Seconds before copied secrets are cleared from the clipboard. 0 = never. */
  clipboardClearSeconds: number;
  /** Order of the vault list. */
  sort: "name" | "updated";
}

const DEFAULTS: Settings = { autoLockMinutes: 5, clipboardClearSeconds: 45, sort: "name" };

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

  setClipboardClearSeconds(clipboardClearSeconds.value);

  watch(
    [autoLockMinutes, clipboardClearSeconds, sort],
    () => {
      try {
        localStorage.setItem(
          STORAGE_KEY,
          JSON.stringify({
            autoLockMinutes: autoLockMinutes.value,
            clipboardClearSeconds: clipboardClearSeconds.value,
            sort: sort.value,
          }),
        );
      } catch {
        /* storage unavailable */
      }
      setClipboardClearSeconds(clipboardClearSeconds.value);
    },
    { immediate: true },
  );

  return { autoLockMinutes, clipboardClearSeconds, sort };
});
