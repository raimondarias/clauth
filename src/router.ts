import { createRouter, createWebHashHistory } from "vue-router";
import { useVaultStore } from "@/stores/vault";
import UnlockView from "@/views/UnlockView.vue";
import VaultView from "@/views/VaultView.vue";
import AuthenticatorView from "@/views/AuthenticatorView.vue";
import GeneratorView from "@/views/GeneratorView.vue";
import SettingsView from "@/views/SettingsView.vue";
import HealthView from "@/views/HealthView.vue";
import MainLayout from "@/layouts/MainLayout.vue";

const router = createRouter({
  history: createWebHashHistory(),
  routes: [
    { path: "/", redirect: "/vault" },
    { path: "/unlock", name: "unlock", component: UnlockView },
    {
      path: "/",
      component: MainLayout,
      children: [
        { path: "vault", name: "vault", component: VaultView },
        { path: "authenticator", name: "authenticator", component: AuthenticatorView },
        { path: "generator", name: "generator", component: GeneratorView },
        { path: "health", name: "health", component: HealthView },
        { path: "settings", name: "settings", component: SettingsView },
      ],
    },
    { path: "/:pathMatch(.*)*", redirect: "/vault" },
  ],
});

let statusLoaded = false;

router.beforeEach(async (to) => {
  const vault = useVaultStore();
  if (!statusLoaded) {
    await vault.refreshStatus();
    statusLoaded = true;
  }
  if (to.name === "unlock") {
    return vault.unlocked ? { name: "vault" } : true;
  }
  // After a recovery-code unlock nothing can be saved until a new master
  // password is set, so keep the user on the screen that does it.
  if (vault.unlocked && vault.needsNewPassword && to.name !== "settings") {
    return { name: "settings" };
  }
  if (!vault.unlocked) {
    return { name: "unlock" };
  }
  return true;
});

export default router;
