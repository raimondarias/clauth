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
  Keyboard,
} from "lucide-vue-next";
import PasswordField from "@/components/PasswordField.vue";
import StrengthMeter from "@/components/StrengthMeter.vue";
import ConfirmDialog from "@/components/ConfirmDialog.vue";
import { SHORTCUTS } from "@/lib/shortcuts";
import { useVaultStore } from "@/stores/vault";
import { useSettingsStore } from "@/stores/settings";
import { MIN_MASTER_PASSWORD_LENGTH } from "@/lib/strength";
import { toast } from "@/lib/toast";

const vault = useVaultStore();
const settings = useSettingsStore();
const router = useRouter();

const currentPassword = ref("");
const recoveryPassword = ref("");
const recoveryError = ref("");
const newPassword = ref("");
const confirmPassword = ref("");
const changeError = ref("");
const changing = ref(false);
const confirmImport = ref(false);

const canChange = computed(
  () =>
    newPassword.value.length >= MIN_MASTER_PASSWORD_LENGTH &&
    newPassword.value === confirmPassword.value &&
    (vault.needsNewPassword || currentPassword.value.length > 0) &&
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
    await vault.setNewPassword(vault.needsNewPassword ? null : currentPassword.value, newPassword.value);
    currentPassword.value = "";
    newPassword.value = "";
    confirmPassword.value = "";
    toast("Master password updated", "success");
  } catch (e) {
    changeError.value = vault.errMessage(e);
  } finally {
    changing.value = false;
  }
}

async function onNewRecoveryCode() {
  recoveryError.value = "";
  try {
    await vault.newRecoveryCode(recoveryPassword.value);
    recoveryPassword.value = "";
  } catch (e) {
    recoveryError.value = vault.errMessage(e);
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
        <p class="mt-1 text-sm text-zinc-500">Security, backup and import.</p>
      </div>

      <!-- Recovery-set banner -->
      <div v-if="vault.needsNewPassword" class="flex gap-3 rounded-2xl border border-amber2/40 bg-amber2/10 px-4 py-4">
        <TriangleAlert class="mt-0.5 h-5 w-5 shrink-0 text-amber2" />
        <div>
          <p class="text-sm font-medium text-zinc-100">Set a new master password</p>
          <p class="mt-0.5 text-sm text-zinc-300">
            Recovery unlock. Set a new password below to save changes again.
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
              <p class="text-xs text-zinc-500">Lock after inactivity.</p>
            </div>
            <select v-model.number="settings.autoLockMinutes" class="field select w-auto" aria-label="Auto-lock after">
              <option :value="0">Never</option>
              <option :value="1">1 minute</option>
              <option :value="5">5 minutes</option>
              <option :value="15">15 minutes</option>
              <option :value="30">30 minutes</option>
            </select>
          </div>

          <div class="flex items-center gap-3">
            <div class="flex-1">
              <p class="text-sm text-zinc-200">Clear clipboard</p>
              <p class="text-xs text-zinc-500">After copying a secret.</p>
            </div>
            <select v-model.number="settings.clipboardClearSeconds" class="field select w-auto" aria-label="Clear clipboard after">
              <option :value="0">Never</option>
              <option :value="15">15 seconds</option>
              <option :value="45">45 seconds</option>
              <option :value="90">90 seconds</option>
            </select>
          </div>

          <p class="flex items-start gap-2 rounded-lg bg-panel-2 px-3 py-2.5 text-xs text-zinc-500">
            <Check class="mt-0.5 h-3.5 w-3.5 shrink-0 text-mint" />
            Secrets stay on this device. Encrypted before disk or cloud.
          </p>
        </div>
      </section>

      <!-- Master password -->
      <section class="rounded-2xl border border-line bg-panel p-4 sm:p-5" aria-labelledby="pw-h">
        <h2 id="pw-h" class="flex items-center gap-2 text-sm font-semibold text-zinc-100">
          <KeyRound class="h-4.5 w-4.5 text-accent-2" /> Master password
        </h2>

        <form class="mt-4 space-y-4" @submit.prevent="changePassword">
          <p v-if="changeError" class="alert-error">{{ changeError }}</p>
          <PasswordField v-if="!vault.needsNewPassword" v-model="currentPassword" label="Current password" autocomplete="current-password" />
          <PasswordField v-model="newPassword" label="New password" placeholder="12+ characters" autocomplete="new-password" />
          <StrengthMeter :password="newPassword" show-checks />
          <PasswordField v-model="confirmPassword" label="Confirm" placeholder="Repeat it" autocomplete="new-password" />
          <button
            type="submit"
            class="btn btn-primary"
            :disabled="!canChange"
          >
            {{ vault.needsNewPassword ? "Set password" : "Change password" }}
          </button>
          <p class="text-xs text-zinc-600">Recovery code keeps working.</p>
        </form>
      </section>

      <section v-if="!vault.needsNewPassword" class="rounded-2xl border border-line bg-panel p-4 sm:p-5" aria-labelledby="rc-h">
        <h2 id="rc-h" class="flex items-center gap-2 text-sm font-semibold text-zinc-100">
          <KeyRound class="h-4 w-4 text-amber2" /> Recovery code
        </h2>
        <p class="mt-1 text-sm text-zinc-500">
          Lost it, or never saved it? Generate a new one. The old code stops working.
        </p>
        <form class="mt-3 space-y-3" @submit.prevent="onNewRecoveryCode">
          <PasswordField v-model="recoveryPassword" label="Current password" autocomplete="current-password" />
          <p v-if="recoveryError" class="alert-error">{{ recoveryError }}</p>
          <button type="submit" class="btn btn-secondary" :disabled="!recoveryPassword || vault.busy">
            Generate new code
          </button>
        </form>
      </section>

      <!-- Backup & sync -->
      <section class="rounded-2xl border border-line bg-panel p-4 sm:p-5" aria-labelledby="bk-h">
        <h2 id="bk-h" class="flex items-center gap-2 text-sm font-semibold text-zinc-100">
          <Cloud class="h-4.5 w-4.5 text-accent-2" /> Backup &amp; sync
        </h2>
        <p class="mt-2 text-sm leading-relaxed text-zinc-400">
          Backups are <strong class="text-zinc-200">encrypted files</strong>. Safe for Drive, iCloud or any folder.
        </p>

        <div class="mt-4 grid gap-3 sm:grid-cols-2">
          <button class="flex items-start gap-3 rounded-xl border border-line-2 bg-panel-2 px-4 py-3.5 text-left transition-all duration-150 hover:-translate-y-px hover:border-accent/60 hover:shadow-lift active:translate-y-0" @click="onExport">
            <HardDriveUpload class="mt-0.5 h-5 w-5 shrink-0 text-accent-2" />
            <span>
              <span class="block text-sm font-medium text-zinc-100">Export backup</span>
              <span class="mt-0.5 block text-xs text-zinc-500">Encrypted vault file.</span>
            </span>
          </button>
          <button class="flex items-start gap-3 rounded-xl border border-line-2 bg-panel-2 px-4 py-3.5 text-left transition-all duration-150 hover:-translate-y-px hover:border-accent/60 hover:shadow-lift active:translate-y-0" @click="confirmImport = true">
            <HardDriveDownload class="mt-0.5 h-5 w-5 shrink-0 text-accent-2" />
            <span>
              <span class="block text-sm font-medium text-zinc-100">Import backup</span>
              <span class="mt-0.5 block text-xs text-zinc-500">Restore from a backup file.</span>
            </span>
          </button>
        </div>

        <div class="mt-3.5 flex items-center gap-3 rounded-xl border border-line bg-panel-2 px-4 py-3">
          <Cloud class="h-5 w-5 shrink-0 text-zinc-500" />
          <p class="flex-1 text-sm text-zinc-400">
            Automatic cloud sync
            <span class="block text-xs text-zinc-600">For now, keep the backup in a synced folder.</span>
          </p>
          <span class="rounded-md border border-line bg-panel-3 px-2 py-1 text-[11px] text-zinc-500">Soon</span>
        </div>
      </section>

      <!-- Keyboard shortcuts -->
      <section class="rounded-2xl border border-line bg-panel p-4 sm:p-5" aria-labelledby="kb-h">
        <h2 id="kb-h" class="flex items-center gap-2 text-sm font-semibold text-zinc-100">
          <Keyboard class="h-4.5 w-4.5 text-zinc-400" /> Keyboard shortcuts
        </h2>
        <dl class="mt-3 space-y-1.5 text-sm">
          <div v-for="s in SHORTCUTS" :key="s.keys" class="flex items-center justify-between gap-3">
            <dt class="text-zinc-500">{{ s.label }}</dt>
            <dd><kbd class="rounded border border-line bg-panel-3 px-1.5 py-0.5 font-mono text-xs whitespace-nowrap text-zinc-200">{{ s.keys }}</kbd></dd>
          </div>
        </dl>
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
        <button class="btn btn-secondary mt-4" @click="onLock">
          <Lock class="h-4 w-4" /> Lock now
        </button>
      </section>
    </div>

    <ConfirmDialog
      v-if="confirmImport"
      title="Replace this vault?"
      message="Importing a backup replaces the vault on this device. Your current vault is kept in a &quot;backups&quot; folder next to it. You will need the backup's master password to unlock."
      confirm-label="Choose backup…"
      @confirm="onImport"
      @cancel="confirmImport = false"
    />
  </div>
</template>
