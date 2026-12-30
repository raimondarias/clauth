import { defineStore } from "pinia";
import { ref, watch } from "vue";
import { setClipboardClearSeconds } from "@/lib/clipboard";

const STORAGE_KEY = "clauth.settings.v1";

interface Settings {
  /** Minutes of inactivity before auto-lock. 0 = never (not recommended). */
  autoLockMinutes: number;
  /** Seconds before copied secrets are cleared from the clipboard. 0 = never. */
  clipboardClearSeconds: number;
  theme: "dark" | "light";
}

function load(): Settings {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (raw) return { autoLockMinutes: 5, clipboardClearSeconds: 45, theme: "dark", ...JSON.parse(raw) };
  } catch {
    /* ignore */
  }
  return { autoLockMinutes: 5, clipboardClearSeconds: 45, theme: "dark" };
}

export const useSettingsStore = defineStore("settings", () => {
  const initial = load();
  const autoLockMinutes = ref(initial.autoLockMinutes);
  const clipboardClearSeconds = ref(initial.clipboardClearSeconds);
  const theme = ref<Settings["theme"]>(initial.theme);

  setClipboardClearSeconds(clipboardClearSeconds.value);

  watch(
    [autoLockMinutes, clipboardClearSeconds, theme],
    () => {
      try {
        localStorage.setItem(
          STORAGE_KEY,
          JSON.stringify({
            autoLockMinutes: autoLockMinutes.value,
            clipboardClearSeconds: clipboardClearSeconds.value,
            theme: theme.value,
          }),
        );
      } catch {
        /* storage unavailable */
      }
      setClipboardClearSeconds(clipboardClearSeconds.value);
      document.documentElement.classList.toggle("dark", theme.value === "dark");
    },
    { immediate: true },
  );

  return { autoLockMinutes, clipboardClearSeconds, theme };
});
