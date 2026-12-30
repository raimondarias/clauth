import { createApp } from "vue";
import { createPinia } from "pinia";
import App from "./App.vue";
import router from "./router";
import { useSettingsStore } from "./stores/settings";
import { useVaultStore } from "./stores/vault";
import "./assets/main.css";

const app = createApp(App);
const pinia = createPinia();
app.use(pinia);
app.use(router);

// Apply persisted settings (theme class, clipboard timer) before mount.
useSettingsStore(pinia);

const vault = useVaultStore(pinia);
void vault.refreshStatus();

// --- Auto-lock on inactivity (main window) ---
let idleTimer: ReturnType<typeof setTimeout> | null = null;
let lastActivity = Date.now();

function armIdleTimer() {
  const settings = useSettingsStore(pinia);
  if (idleTimer) clearTimeout(idleTimer);
  const minutes = settings.autoLockMinutes;
  if (!minutes || minutes <= 0) return;
  idleTimer = setTimeout(async () => {
    if (Date.now() - lastActivity >= minutes * 60_000) {
      const v = useVaultStore(pinia);
      if (v.unlocked) {
        await v.lock();
        if (router.currentRoute.value.name !== "unlock") {
          await router.replace({ name: "unlock" });
        }
      }
    } else {
      armIdleTimer();
    }
  }, minutes * 60_000);
}

for (const event of ["mousemove", "mousedown", "keydown", "touchstart", "wheel"] as const) {
  window.addEventListener(event, () => {
    lastActivity = Date.now();
    armIdleTimer();
  }, { passive: true });
}
armIdleTimer();

// Autolock when the window loses focus / becomes hidden (privacy on shared screens).
document.addEventListener("visibilitychange", async () => {
  if (document.visibilityState === "hidden") {
    const v = useVaultStore(pinia);
    const settings = useSettingsStore(pinia);
    // Only lock if hidden for longer than the configured idle window;
    // a quick tab switch shouldn't kick the user out mid-task.
    if (v.unlocked && settings.autoLockMinutes > 0 && Date.now() - lastActivity >= settings.autoLockMinutes * 60_000) {
      await v.lock();
      if (router.currentRoute.value.name !== "unlock") {
        await router.replace({ name: "unlock" });
      }
    }
  }
});

// --- Ctrl/Cmd+K focuses search ---
window.addEventListener("keydown", (e) => {
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
    e.preventDefault();
    const input = document.querySelector<HTMLInputElement>('input[type="search"]');
    input?.focus();
    input?.select();
  }
});

app.mount("#app");
