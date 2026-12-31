import { listen } from "@tauri-apps/api/event";
import type { Router } from "vue-router";
import { isTauri } from "./api";
import type { PairRequest } from "./types";
import { useVaultStore } from "@/stores/vault";
import { useUiStore } from "@/stores/ui";

/** Reacts to the events the backend emits (tray, global shortcut, browser). */
export function listenToBackend(router: Router) {
  if (!isTauri) return;
  const vault = useVaultStore();
  const ui = useUiStore();

  void listen("clauth://quick-search", () => ui.openQuickSearch());

  void listen("clauth://locked", async () => {
    vault.resetSession();
    if (router.currentRoute.value.name !== "unlock") await router.replace({ name: "unlock" });
  });

  void listen<PairRequest>("clauth://pair-request", (event) => {
    if (vault.unlocked) vault.pairRequest = event.payload;
  });
}
