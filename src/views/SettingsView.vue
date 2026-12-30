<script setup lang="ts">
import { computed, ref } from "vue";
import { useRouter } from "vue-router";
import {
  Settings as SettingsIcon,
  ShieldCheck,
  Lock,
  KeyRound,
  Cloud,
  HardDriveDownload,
  HardDriveUpload,
  TriangleAlert,
  Check,
} from "lucide-vue-next";
import PasswordField from "@/components/PasswordField.vue";
import StrengthMeter from "@/components/StrengthMeter.vue";
import { useVaultStore } from "@/stores/vault";
import { useSettingsStore } from "@/stores/settings";
import { MIN_MASTER_PASSWORD_LENGTH } from "@/lib/strength";
import { toast } from "@/lib/toast";

const vault = useVaultStore();
const settings = useSettingsStore();
const router = useRouter();

const newPassword = ref("");
const confirmPassword = ref("");
const changeError = ref("");
const changing = ref(false);
const confirmImport = ref(false);

const canChange = computed(
  () =>
    newPassword.value.length >= MIN_MASTER_PASSWORD_LENGTH &&
    newPassword.value === confirmPassword.value &&
    !changing.value,
);

async function changePassword() {
  changeError.value = "";
  if (newPassword.value !== confirmPassword.value) {
    changeError.value = "Passwords do not match.";
    return;
  }
  changing.value = true;
  try {
    await vault.setNewPassword(newPassword.value);
    newPassword.value = "";
    confirmPassword.value = "";
    toast("Master password updated", "success");
  } catch (e) {
    changeError.value = vault.errMessage(e);
  } finally {
    changing.value = false;
  }
}

async function onExport() {
  try {
    await vault.exportBackup();
  } catch (e) {
    toast(vault.errMessage(e), "error");
  }
}

async function onImport() {
  if (!confirmImport.value) {
    confirmImport.value = true;
    return;
  }
  confirmImport.value = false;
  try {
    const done = await vault.importBackup();
    if (done) await router.replace({ name: "unlock" });
  } catch (e) {
    toast(vault.errMessage(e), "error");
  }
}

async function onLock() {
  await vault.lock();
  await router.replace({ name: "unlock" });
}

</script>

<template>
  <div class="flex h-full flex-col overflow-y-auto">
    <div class="mx-auto w-full max-w-2xl space-y-4 px-4 py-5 sm:px-6 sm:py-6">
      <div>
        <h1 class="flex items-center gap-2 text-xl font-semibold tracking-tight text-zinc-50">
          <SettingsIcon class="h-5.5 w-5.5 text-zinc-400" /> Settings
        </h1>
        <p class="mt-1 text-sm text-zinc-500">Security, backups and vault management.</p>
      </div>

      <!-- Recovery-set banner -->
      <div v-if="vault.needsNewPassword" class="flex gap-3 rounded-2xl border border-amber2/40 bg-amber2/10 px-4 py-4">
        <TriangleAlert class="mt-0.5 h-5 w-5 shrink-0 text-amber2" />
        <div>
          <p class="text-sm font-medium text-zinc-100">Set a new master password</p>
          <p class="mt-0.5 text-sm text-zinc-300">
            You unlocked with your recovery code. Choose a new master password below — until you do, Clauth will not save changes to your vault.
          </p>
        </div>
      </div>

      <!-- Security -->
      <section class="rounded-2xl border border-line bg-panel p-4 sm:p-5" aria-labelledby="sec-h">
        <h2 id="sec-h" class="flex items-center gap-2 text-sm font-semibold text-zinc-100">
          <ShieldCheck class="h-4.5 w-4.5 text-mint" /> Security
        </h2>

        <div class="mt-4 space-y-4">
          <div class="flex items-center gap-3">
            <div class="flex-1">
              <p class="text-sm text-zinc-200">Auto-lock when idle</p>
              <p class="text-xs text-zinc-500">Locks the vault after inactivity. Main window only in this build; system-wide idle detection is planned.</p>
            </div>
            <select v-model.number="settings.autoLockMinutes" class="rounded-lg border border-line bg-panel-2 px-2.5 py-2 text-sm text-zinc-100 focus:border-accent focus:outline-none" aria-label="Auto-lock after">
              <option :value="0">Never</option>
              <option :value="1">1 minute</option>
              <option :value="5">5 minutes</option>
              <option :value="15">15 minutes</option>
              <option :value="30">30 minutes</option>
            </select>
          </div>

          <div class="flex items-center gap-3">
            <div class="flex-1">
              <p class="text-sm text-zinc-200">Clear clipboard after copying</p>
              <p class="text-xs text-zinc-500">Removes copied passwords/codes (only if the clipboard still holds what Clauth put there).</p>
            </div>
            <select v-model.number="settings.clipboardClearSeconds" class="rounded-lg border border-line bg-panel-2 px-2.5 py-2 text-sm text-zinc-100 focus:border-accent focus:outline-none" aria-label="Clear clipboard after">
              <option :value="0">Never</option>
              <option :value="15">15 seconds</option>
              <option :value="45">45 seconds</option>
              <option :value="90">90 seconds</option>
            </select>
          </div>

          <p class="flex items-start gap-2 rounded-lg bg-panel-2 px-3 py-2.5 text-xs text-zinc-500">
            <Check class="mt-0.5 h-3.5 w-3.5 shrink-0 text-mint" />
            Secrets are never shown in lists, never sent anywhere, and vault data is encrypted (Argon2id + XChaCha20-Poly1305) before it touches disk.
          </p>
        </div>
      </section>

      <!-- Master password -->
      <section class="rounded-2xl border border-line bg-panel p-4 sm:p-5" aria-labelledby="pw-h">
        <h2 id="pw-h" class="flex items-center gap-2 text-sm font-semibold text-zinc-100">
          <KeyRound class="h-4.5 w-4.5 text-accent-2" /> Master password
        </h2>

        <form class="mt-4 space-y-4" @submit.prevent="changePassword">
          <p v-if="changeError" class="rounded-lg border border-rose2/30 bg-rose2/10 px-3 py-2.5 text-sm text-rose2">{{ changeError }}</p>
          <PasswordField v-model="newPassword" label="New master password" placeholder="At least 12 characters" autocomplete="new-password" />
          <StrengthMeter :password="newPassword" show-checks />
          <PasswordField v-model="confirmPassword" label="Confirm new master password" placeholder="Repeat it exactly" autocomplete="new-password" />
          <button
            type="submit"
            class="rounded-lg bg-accent px-4 py-2.5 text-sm font-medium text-white shadow hover:bg-accent-2 disabled:cursor-not-allowed disabled:opacity-40"
            :disabled="!canChange"
          >
            {{ vault.needsNewPassword ? "Set master password" : "Change master password" }}
          </button>
          <p class="text-xs text-zinc-600">Your recovery code keeps working after a password change.</p>
        </form>
      </section>

      <!-- Backup & sync -->
      <section class="rounded-2xl border border-line bg-panel p-4 sm:p-5" aria-labelledby="bk-h">
        <h2 id="bk-h" class="flex items-center gap-2 text-sm font-semibold text-zinc-100">
          <Cloud class="h-4.5 w-4.5 text-accent-2" /> Backup &amp; sync
        </h2>
        <p class="mt-2 text-sm leading-relaxed text-zinc-400">
          Clauth backups are <strong class="text-zinc-200">fully encrypted files</strong> — safe to keep in Google Drive, iCloud, Dropbox or any folder. Nothing readable ever leaves your device.
        </p>

        <div class="mt-4 grid gap-3 sm:grid-cols-2">
          <button class="flex items-start gap-3 rounded-xl border border-line-2 bg-panel-2 px-4 py-3.5 text-left transition hover:border-accent" @click="onExport">
            <HardDriveUpload class="mt-0.5 h-5 w-5 shrink-0 text-accent-2" />
            <span>
              <span class="block text-sm font-medium text-zinc-100">Export encrypted backup</span>
              <span class="mt-0.5 block text-xs text-zinc-500">Save the encrypted vault file anywhere you like.</span>
            </span>
          </button>
          <button class="flex items-start gap-3 rounded-xl border border-line-2 bg-panel-2 px-4 py-3.5 text-left transition hover:border-accent" @click="onImport">
            <HardDriveDownload class="mt-0.5 h-5 w-5 shrink-0 text-accent-2" />
            <span>
              <span class="block text-sm font-medium text-zinc-100">{{ confirmImport ? "Tap again to replace local vault" : "Import encrypted backup" }}</span>
              <span class="mt-0.5 block text-xs text-zinc-500">
                {{ confirmImport ? "This replaces the vault on this device. You will unlock with that backup’s master password." : "Restore from a backup file (e.g. from Drive)." }}
              </span>
            </span>
          </button>
        </div>

        <div class="mt-3.5 flex items-center gap-3 rounded-xl border border-line bg-panel-2 px-4 py-3">
          <Cloud class="h-5 w-5 shrink-0 text-zinc-500" />
          <p class="flex-1 text-sm text-zinc-400">
            Google Drive / iCloud automatic sync
            <span class="block text-xs text-zinc-600">Coming next: put your encrypted backup in a synced folder today (Drive desktop, iCloud Drive) — native sync with conflict handling follows.</span>
          </p>
          <span class="rounded-md border border-line bg-panel-3 px-2 py-1 text-[11px] text-zinc-500">Planned</span>
        </div>
      </section>

      <!-- Session -->
      <section class="rounded-2xl border border-line bg-panel p-4 sm:p-5" aria-labelledby="sess-h">
        <h2 id="sess-h" class="flex items-center gap-2 text-sm font-semibold text-zinc-100">
          <Lock class="h-4.5 w-4.5 text-zinc-400" /> Session
        </h2>
        <dl class="mt-3 space-y-1.5 text-sm">
          <div class="flex justify-between"><dt class="text-zinc-500">Vault revision</dt><dd class="font-mono text-zinc-200">{{ vault.revision ?? "—" }}</dd></div>
          <div class="flex justify-between"><dt class="text-zinc-500">Items</dt><dd class="text-zinc-200">{{ vault.items.filter((i) => !i.deletedAt).length }}</dd></div>
          <div class="flex justify-between"><dt class="text-zinc-500">Platform</dt><dd class="text-zinc-200">{{ vault.mode === "tauri" ? "Desktop / mobile app" : "Browser demo" }}</dd></div>
        </dl>
        <button class="mt-4 flex items-center gap-2 rounded-lg border border-line-2 px-4 py-2.5 text-sm text-zinc-200 hover:bg-panel-3" @click="onLock">
          <Lock class="h-4 w-4" /> Lock vault now
        </button>
      </section>
    </div>
  </div>
</template>
