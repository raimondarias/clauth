<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { useRouter } from "vue-router";
import {
  AppWindow,
  ChevronRight,
  ClipboardX,
  Download,
  Fingerprint,
  FileUp,
  HeartPulse,
  Keyboard,
  KeyRound,
  LifeBuoy,
  Lock,
  Timer,
  TriangleAlert,
  Upload,
} from "lucide-vue-next";
import PasswordField from "@/components/PasswordField.vue";
import PasswordChangeForm from "@/components/PasswordChangeForm.vue";
import ConfirmDialog from "@/components/ConfirmDialog.vue";
import Disclosure from "@/components/Disclosure.vue";
import Modal from "@/components/Modal.vue";
import Switch from "@/components/Switch.vue";
import AutoBackupRow from "@/components/AutoBackupRow.vue";
import GoogleDriveRow from "@/components/GoogleDriveRow.vue";
import ExportModal from "@/components/ExportModal.vue";
import UpdatesRow from "@/components/UpdatesRow.vue";
import PinRow from "@/components/PinRow.vue";
import ExtensionSettings from "@/components/ExtensionSettings.vue";
import { isMobile } from "@/lib/api";
import { SHORTCUTS } from "@/lib/shortcuts";
import { useVaultStore } from "@/stores/vault";
import { useUiStore } from "@/stores/ui";
import { useSettingsStore } from "@/stores/settings";
import { toast } from "@/lib/toast";

const vault = useVaultStore();
const ui = useUiStore();
const settings = useSettingsStore();
const router = useRouter();

const dialog = ref<"password" | "recovery" | "biometric" | null>(null);
const biometricPassword = ref("");
const biometricError = ref("");
const recoveryPassword = ref("");
const recoveryError = ref("");
const confirmImport = ref(false);
const exportOpen = ref(false);
const shortcutsOpen = ref(false);

const lockChoices = [
  { value: 1, label: "1 min" },
  { value: 5, label: "5 min" },
  { value: 15, label: "15 min" },
  { value: 30, label: "30 min" },
  { value: 0, label: "Never" },
];
const clearChoices = [
  { value: 15, label: "15 sec" },
  { value: 45, label: "45 sec" },
  { value: 90, label: "90 sec" },
  { value: 0, label: "Never" },
];

const lockText = computed(() => {
  const m = settings.autoLockMinutes;
  return m ? `After ${m} minute${m === 1 ? "" : "s"} without activity` : "Never, stays open until you lock it";
});
const clearText = computed(() => {
  const s = settings.clipboardClearSeconds;
  return s ? `Copied secrets are erased after ${s} seconds` : "Never, copied secrets stay on the clipboard";
});

onMounted(() => void vault.refreshBiometric());

const biometricText = computed(() =>
  vault.biometric.available
    ? "Open your vault without typing. Changing your password turns it off"
    : "Not available on this computer",
);

async function onBiometricSwitch(on: boolean) {
  if (on) return openDialog("biometric");
  try {
    await vault.disableBiometric();
  } catch (e) {
    toast(vault.errMessage(e), "error");
  }
}

async function onEnableBiometric() {
  if (!biometricPassword.value || vault.busy) return;
  biometricError.value = "";
  try {
    await vault.enableBiometric(biometricPassword.value);
    closeDialog();
  } catch (e) {
    const message = vault.errMessage(e);
    if (message !== "biometric check was cancelled") biometricError.value = message;
  }
}

function openDialog(which: "password" | "recovery" | "biometric") {
  biometricPassword.value = "";
  biometricError.value = "";
  recoveryPassword.value = "";
  recoveryError.value = "";
  dialog.value = which;
}

function closeDialog() {
  if (vault.busy) return;
  dialog.value = null;
  recoveryPassword.value = "";
  biometricPassword.value = "";
}

async function onNewRecoveryCode() {
  if (!recoveryPassword.value || vault.busy) return;
  recoveryError.value = "";
  try {
    await vault.newRecoveryCode(recoveryPassword.value);
    closeDialog();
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
    <div class="mx-auto w-full max-w-2xl space-y-7 px-4 pt-2 pb-10 sm:px-6">
      <h1 class="page-title">Settings</h1>

      <!-- After a recovery-code unlock this form comes first. -->
      <section v-if="vault.needsNewPassword" class="panel p-5" aria-labelledby="new-pw-h">
        <div class="mb-4 flex gap-3">
          <TriangleAlert class="mt-0.5 h-5 w-5 shrink-0 text-amber2" />
          <div>
            <h2 id="new-pw-h" class="font-semibold text-zinc-50">Set a new master password</h2>
            <p class="mt-0.5 text-sm text-zinc-400">You used your recovery code. Choose a new password to keep saving changes.</p>
          </div>
        </div>
        <PasswordChangeForm />
      </section>

      <section aria-labelledby="sec-h">
        <h2 id="sec-h" class="section-title">Security</h2>
        <div class="panel divide-y divide-line overflow-hidden">
          <div class="row flex-wrap">
            <span class="row-icon"><Timer class="h-4.5 w-4.5" /></span>
            <div class="min-w-0 flex-1">
              <p class="text-[15px] text-zinc-100">Lock automatically</p>
              <p class="text-[13px] text-zinc-500">{{ lockText }}</p>
            </div>
            <div class="segmented w-full grid-cols-5 sm:w-auto" role="group" aria-label="Lock automatically">
              <button
                v-for="c in lockChoices"
                :key="c.value"
                type="button"
                class="segment px-2"
                :class="{ 'segment-active': settings.autoLockMinutes === c.value }"
                :aria-pressed="settings.autoLockMinutes === c.value"
                @click="settings.autoLockMinutes = c.value"
              >
                {{ c.label }}
              </button>
            </div>
          </div>

          <div class="row flex-wrap">
            <span class="row-icon"><ClipboardX class="h-4.5 w-4.5" /></span>
            <div class="min-w-0 flex-1">
              <p class="text-[15px] text-zinc-100">Clear the clipboard</p>
              <p class="text-[13px] text-zinc-500">{{ clearText }}</p>
            </div>
            <div class="segmented w-full grid-cols-4 sm:w-auto" role="group" aria-label="Clear the clipboard">
              <button
                v-for="c in clearChoices"
                :key="c.value"
                type="button"
                class="segment px-2"
                :class="{ 'segment-active': settings.clipboardClearSeconds === c.value }"
                :aria-pressed="settings.clipboardClearSeconds === c.value"
                @click="settings.clipboardClearSeconds = c.value"
              >
                {{ c.label }}
              </button>
            </div>
          </div>

          <template v-if="!vault.needsNewPassword">
            <div class="row">
              <span class="row-icon"><Fingerprint class="h-4.5 w-4.5" /></span>
              <div class="min-w-0 flex-1">
                <p class="text-[15px] text-zinc-100">Unlock with {{ vault.biometric.name }}</p>
                <p class="text-[13px] text-zinc-500">{{ biometricText }}</p>
              </div>
              <Switch
                :model-value="vault.biometric.available && vault.biometric.enabled"
                :disabled="!vault.biometric.available"
                :label="`Unlock with ${vault.biometric.name}`"
                @update:model-value="onBiometricSwitch"
              />
            </div>
            <PinRow v-if="vault.pinSupported" />
            <button type="button" class="row cursor-pointer -outline-offset-2 hover:bg-panel-2" @click="openDialog('password')">
              <span class="row-icon"><KeyRound class="h-4.5 w-4.5" /></span>
              <span class="min-w-0 flex-1">
                <span class="block text-[15px] text-zinc-100">Change password</span>
                <span class="block text-[13px] text-zinc-500">The one that opens your vault</span>
              </span>
              <ChevronRight class="h-4.5 w-4.5 shrink-0 text-zinc-600" />
            </button>
            <button type="button" class="row cursor-pointer -outline-offset-2 hover:bg-panel-2" @click="openDialog('recovery')">
              <span class="row-icon"><LifeBuoy class="h-4.5 w-4.5" /></span>
              <span class="min-w-0 flex-1">
                <span class="block text-[15px] text-zinc-100">New recovery code</span>
                <span class="block text-[13px] text-zinc-500">For when you lose it. The old one stops working</span>
              </span>
              <ChevronRight class="h-4.5 w-4.5 shrink-0 text-zinc-600" />
            </button>
            <button type="button" class="row cursor-pointer -outline-offset-2 hover:bg-panel-2" @click="router.push({ name: 'health' })">
              <span class="row-icon"><HeartPulse class="h-4.5 w-4.5" /></span>
              <span class="min-w-0 flex-1">
                <span class="block text-[15px] text-zinc-100">Password health</span>
                <span class="block text-[13px] text-zinc-500">Find weak and reused passwords</span>
              </span>
              <ChevronRight class="h-4.5 w-4.5 shrink-0 text-zinc-600" />
            </button>
          </template>
        </div>
      </section>

      <section v-if="!isMobile" aria-labelledby="quick-h">
        <h2 id="quick-h" class="section-title">Quick access</h2>
        <div class="panel overflow-hidden">
          <div class="row">
            <span class="row-icon"><AppWindow class="h-4.5 w-4.5" /></span>
            <div class="min-w-0 flex-1">
              <p class="text-[15px] text-zinc-100">Keep running in the menu bar when closed</p>
              <p class="text-[13px] text-zinc-500">Closing the window hides it, so quick search stays one shortcut away</p>
            </div>
            <Switch v-model="settings.closeToTray" label="Keep running in the menu bar when closed" />
          </div>
        </div>
      </section>

      <ExtensionSettings v-if="!isMobile && !vault.needsNewPassword" />

      <section aria-labelledby="data-h">
        <h2 id="data-h" class="section-title">Your data</h2>
        <div class="panel divide-y divide-line overflow-hidden">
          <button type="button" class="row cursor-pointer -outline-offset-2 hover:bg-panel-2" @click="ui.importOpen = true">
            <span class="row-icon"><FileUp class="h-4.5 w-4.5" /></span>
            <span class="min-w-0 flex-1">
              <span class="block text-[15px] text-zinc-100">Import from another app</span>
              <span class="block text-[13px] text-zinc-500">Bring your passwords and codes with you</span>
            </span>
            <ChevronRight class="h-4.5 w-4.5 shrink-0 text-zinc-600" />
          </button>
          <button type="button" class="row cursor-pointer -outline-offset-2 hover:bg-panel-2" @click="exportOpen = true">
            <span class="row-icon"><Download class="h-4.5 w-4.5" /></span>
            <span class="min-w-0 flex-1">
              <span class="block text-[15px] text-zinc-100">Export or back up</span>
              <span class="block text-[13px] text-zinc-500">A locked backup, or a file for another app</span>
            </span>
            <ChevronRight class="h-4.5 w-4.5 shrink-0 text-zinc-600" />
          </button>
          <AutoBackupRow v-if="!isMobile && !vault.needsNewPassword" />
          <GoogleDriveRow v-if="!isMobile && !vault.needsNewPassword" />
          <button type="button" class="row cursor-pointer -outline-offset-2 hover:bg-panel-2" @click="confirmImport = true">
            <span class="row-icon"><Upload class="h-4.5 w-4.5" /></span>
            <span class="min-w-0 flex-1">
              <span class="block text-[15px] text-zinc-100">Restore a backup</span>
              <span class="block text-[13px] text-zinc-500">Replaces what is on this device</span>
            </span>
            <ChevronRight class="h-4.5 w-4.5 shrink-0 text-zinc-600" />
          </button>
        </div>
      </section>

      <div class="panel divide-y divide-line overflow-hidden">
        <UpdatesRow v-if="!isMobile" />
        <div class="row items-start">
          <span class="row-icon"><Keyboard class="h-4.5 w-4.5" /></span>
          <div class="min-w-0 flex-1 pt-1">
            <Disclosure v-model="shortcutsOpen" label="Keyboard shortcuts">
              <dl class="space-y-2 text-sm">
                <div v-for="s in SHORTCUTS" :key="s.keys" class="flex items-center justify-between gap-3">
                  <dt class="text-zinc-400">{{ s.label }}</dt>
                  <dd><kbd class="rounded-md bg-panel-3 px-1.5 py-0.5 font-mono text-xs whitespace-nowrap text-zinc-200">{{ s.keys }}</kbd></dd>
                </div>
              </dl>
            </Disclosure>
          </div>
        </div>
        <button type="button" class="row cursor-pointer -outline-offset-2 hover:bg-panel-2" @click="onLock">
          <span class="row-icon"><Lock class="h-4.5 w-4.5" /></span>
          <span class="min-w-0 flex-1 text-[15px] text-zinc-100">Lock now</span>
        </button>
      </div>

      <p class="text-center text-xs text-zinc-600">Everything is encrypted on this device.</p>
    </div>

    <ExportModal v-if="exportOpen" :backup="onExport" @close="exportOpen = false" />

    <Modal v-if="dialog === 'password'" title="Change password" @close="closeDialog">
      <div class="overflow-y-auto px-5 pt-2 pb-6 sm:px-6">
        <PasswordChangeForm @done="dialog = null" />
      </div>
    </Modal>

    <Modal v-if="dialog === 'recovery'" title="New recovery code" :busy="vault.busy" @close="closeDialog">
      <form class="space-y-4 overflow-y-auto px-5 pt-2 pb-6 sm:px-6" @submit.prevent="onNewRecoveryCode">
        <p class="text-sm text-zinc-400">Enter your password. You will get a new code, and the old one stops working.</p>
        <PasswordField v-model="recoveryPassword" label="Current password" autocomplete="current-password" />
        <p v-if="recoveryError" class="alert-error" role="alert">{{ recoveryError }}</p>
        <button type="submit" class="btn btn-primary btn-lg w-full" :disabled="!recoveryPassword || vault.busy">
          Create new code
        </button>
      </form>
    </Modal>

    <Modal v-if="dialog === 'biometric'" :title="`Turn on ${vault.biometric.name}`" :busy="vault.busy" @close="closeDialog">
      <form class="space-y-4 overflow-y-auto px-5 pt-2 pb-6 sm:px-6" @submit.prevent="onEnableBiometric">
        <p class="text-sm text-zinc-400">Enter your master password to allow {{ vault.biometric.name }} to open this vault. Changing the password turns it off again.</p>
        <PasswordField v-model="biometricPassword" label="Master password" autocomplete="current-password" />
        <p v-if="biometricError" class="alert-error" role="alert">{{ biometricError }}</p>
        <button type="submit" class="btn btn-primary btn-lg w-full" :disabled="!biometricPassword || vault.busy">
          Turn on
        </button>
      </form>
    </Modal>

    <ConfirmDialog
      v-if="confirmImport"
      title="Replace this vault?"
      message="Restoring a backup replaces the vault on this device. Your current vault is kept in a &quot;backups&quot; folder next to it. You will need the backup's master password to unlock."
      confirm-label="Choose backup…"
      @confirm="onImport"
      @cancel="confirmImport = false"
    />
  </div>
</template>
