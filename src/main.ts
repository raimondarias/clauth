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
// Compared against the wall clock on a short interval: a single long
// timeout is delayed by system sleep and background throttling.
let lastActivity = Date.now();

async function lockIfIdle() {
  const settings = useSettingsStore(pinia);
  const v = useVaultStore(pinia);
  const minutes = settings.autoLockMinutes;
  if (!v.unlocked || !minutes || minutes <= 0) return;
  if (Date.now() - lastActivity < minutes * 60_000) return;
  await v.lock();
  if (router.currentRoute.value.name !== "unlock") {
    await router.replace({ name: "unlock" });
  }
}

async function onActivity() {
  // Check first: the event that wakes a sleeping machine must not count.
  await lockIfIdle();
  lastActivity = Date.now();
}

for (const event of ["mousemove", "mousedown", "keydown", "touchstart", "wheel"] as const) {
  window.addEventListener(event, () => void onActivity(), { passive: true });
}
setInterval(() => void lockIfIdle(), 5_000);
document.addEventListener("visibilitychange", () => void lockIfIdle());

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
