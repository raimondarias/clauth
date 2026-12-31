<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { useRouter } from "vue-router";
import { useI18n } from "vue-i18n";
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
import LanguagePicker from "@/components/LanguagePicker.vue";
import { isMobile } from "@/lib/api";
import { SHORTCUTS } from "@/lib/shortcuts";
import { formatNumber } from "@/lib/i18n";
import { useVaultStore } from "@/stores/vault";
import { useUiStore } from "@/stores/ui";
import { useSettingsStore } from "@/stores/settings";
import { toast } from "@/lib/toast";

const vault = useVaultStore();
const ui = useUiStore();
const settings = useSettingsStore();
const router = useRouter();
const { t } = useI18n();

const dialog = ref<"password" | "recovery" | "biometric" | null>(null);
const biometricPassword = ref("");
const biometricError = ref("");
const recoveryPassword = ref("");
const recoveryError = ref("");
const confirmImport = ref(false);
const exportOpen = ref(false);
const shortcutsOpen = ref(false);

const lockChoices = computed(() => [
  { value: 1, label: t("settings.minShort", { count: formatNumber(1) }, 1) },
  { value: 5, label: t("settings.minShort", { count: formatNumber(5) }, 5) },
  { value: 15, label: t("settings.minShort", { count: formatNumber(15) }, 15) },
  { value: 30, label: t("settings.minShort", { count: formatNumber(30) }, 30) },
  { value: 0, label: t("settings.never") },
]);
const clearChoices = computed(() => [
  { value: 15, label: t("settings.secShort", { count: formatNumber(15) }, 15) },
  { value: 45, label: t("settings.secShort", { count: formatNumber(45) }, 45) },
  { value: 90, label: t("settings.secShort", { count: formatNumber(90) }, 90) },
  { value: 0, label: t("settings.never") },
]);

const lockText = computed(() => {
  const m = settings.autoLockMinutes;
  return m
    ? t("settings.lockText", { count: formatNumber(m) }, m)
    : t("settings.neverLock");
});
const clearText = computed(() => {
  const s = settings.clipboardClearSeconds;
  return s
    ? t("settings.clearText", { count: formatNumber(s) }, s)
    : t("settings.neverClear");
});

onMounted(() => void vault.refreshBiometric());

const biometricName = computed(() =>
  vault.biometric.name === "Biometrics" ? t("biometrics.generic") : vault.biometric.name,
);

const biometricText = computed(() =>
  vault.biometric.available ? t("settings.biometricAvailable") : t("settings.biometricUnavailable"),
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
    if (message !== t("errors.biometricCancelled")) biometricError.value = message;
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
      <h1 class="page-title">{{ t("settings.title") }}</h1>

      <!-- After a recovery-code unlock this form comes first. -->
      <section v-if="vault.needsNewPassword" class="panel p-5" aria-labelledby="new-pw-h">
        <div class="mb-4 flex gap-3">
          <TriangleAlert class="mt-0.5 h-5 w-5 shrink-0 text-amber2" />
          <div>
            <h2 id="new-pw-h" class="font-semibold text-zinc-50">{{ t("settings.newPasswordHeading") }}</h2>
            <p class="mt-0.5 text-sm text-zinc-400">{{ t("settings.newPasswordBody") }}</p>
          </div>
        </div>
        <PasswordChangeForm />
      </section>

      <section aria-labelledby="sec-h">
        <h2 id="sec-h" class="section-title">{{ t("settings.security") }}</h2>
        <div class="panel divide-y divide-line overflow-hidden">
          <div class="row flex-wrap">
            <span class="row-icon"><Timer class="h-4.5 w-4.5" /></span>
            <div class="min-w-0 flex-1">
              <p class="text-[15px] text-zinc-100">{{ t("settings.lockAutomatically") }}</p>
              <p class="text-[13px] text-zinc-500">{{ lockText }}</p>
            </div>
            <div class="segmented w-full grid-cols-5 sm:w-auto" role="group" :aria-label="t('settings.lockAutomatically')">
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
              <p class="text-[15px] text-zinc-100">{{ t("settings.clearClipboard") }}</p>
              <p class="text-[13px] text-zinc-500">{{ clearText }}</p>
            </div>
            <div class="segmented w-full grid-cols-4 sm:w-auto" role="group" :aria-label="t('settings.clearClipboard')">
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
                <p class="text-[15px] text-zinc-100">{{ t("settings.unlockWith", { name: biometricName }) }}</p>
                <p class="text-[13px] text-zinc-500">{{ biometricText }}</p>
              </div>
              <Switch
                :model-value="vault.biometric.available && vault.biometric.enabled"
                :disabled="!vault.biometric.available"
                :label="t('settings.unlockWith', { name: biometricName })"
                @update:model-value="onBiometricSwitch"
              />
            </div>
            <PinRow v-if="vault.pinSupported" />
            <button type="button" class="row cursor-pointer -outline-offset-2 hover:bg-panel-2" @click="openDialog('password')">
              <span class="row-icon"><KeyRound class="h-4.5 w-4.5" /></span>
              <span class="min-w-0 flex-1">
                <span class="block text-[15px] text-zinc-100">{{ t("settings.changePassword") }}</span>
                <span class="block text-[13px] text-zinc-500">{{ t("settings.changePasswordDesc") }}</span>
              </span>
              <ChevronRight class="h-4.5 w-4.5 shrink-0 text-zinc-600 rtl:rotate-180" />
            </button>
            <button type="button" class="row cursor-pointer -outline-offset-2 hover:bg-panel-2" @click="openDialog('recovery')">
              <span class="row-icon"><LifeBuoy class="h-4.5 w-4.5" /></span>
              <span class="min-w-0 flex-1">
                <span class="block text-[15px] text-zinc-100">{{ t("settings.newRecoveryCode") }}</span>
                <span class="block text-[13px] text-zinc-500">{{ t("settings.newRecoveryCodeDesc") }}</span>
              </span>
              <ChevronRight class="h-4.5 w-4.5 shrink-0 text-zinc-600 rtl:rotate-180" />
            </button>
            <button type="button" class="row cursor-pointer -outline-offset-2 hover:bg-panel-2" @click="router.push({ name: 'health' })">
              <span class="row-icon"><HeartPulse class="h-4.5 w-4.5" /></span>
              <span class="min-w-0 flex-1">
                <span class="block text-[15px] text-zinc-100">{{ t("settings.passwordHealth") }}</span>
                <span class="block text-[13px] text-zinc-500">{{ t("settings.passwordHealthDesc") }}</span>
              </span>
              <ChevronRight class="h-4.5 w-4.5 shrink-0 text-zinc-600 rtl:rotate-180" />
            </button>
          </template>
        </div>
      </section>

      <section v-if="!isMobile" aria-labelledby="quick-h">
        <h2 id="quick-h" class="section-title">{{ t("settings.quickAccess") }}</h2>
        <div class="panel overflow-hidden">
          <div class="row">
            <span class="row-icon"><AppWindow class="h-4.5 w-4.5" /></span>
            <div class="min-w-0 flex-1">
              <p class="text-[15px] text-zinc-100">{{ t("settings.keepRunning") }}</p>
              <p class="text-[13px] text-zinc-500">{{ t("settings.keepRunningDesc") }}</p>
            </div>
            <Switch v-model="settings.closeToTray" :label="t('settings.keepRunning')" />
          </div>
        </div>
      </section>

      <ExtensionSettings v-if="!isMobile && !vault.needsNewPassword" />

      <section aria-labelledby="data-h">
        <h2 id="data-h" class="section-title">{{ t("settings.yourData") }}</h2>
        <div class="panel divide-y divide-line overflow-hidden">
          <button type="button" class="row cursor-pointer -outline-offset-2 hover:bg-panel-2" @click="ui.importOpen = true">
            <span class="row-icon"><FileUp class="h-4.5 w-4.5" /></span>
            <span class="min-w-0 flex-1">
              <span class="block text-[15px] text-zinc-100">{{ t("settings.importFromAnotherApp") }}</span>
              <span class="block text-[13px] text-zinc-500">{{ t("settings.importDesc") }}</span>
            </span>
            <ChevronRight class="h-4.5 w-4.5 shrink-0 text-zinc-600 rtl:rotate-180" />
          </button>
          <button type="button" class="row cursor-pointer -outline-offset-2 hover:bg-panel-2" @click="exportOpen = true">
            <span class="row-icon"><Download class="h-4.5 w-4.5" /></span>
            <span class="min-w-0 flex-1">
              <span class="block text-[15px] text-zinc-100">{{ t("settings.exportOrBackup") }}</span>
              <span class="block text-[13px] text-zinc-500">{{ t("settings.exportDesc") }}</span>
            </span>
            <ChevronRight class="h-4.5 w-4.5 shrink-0 text-zinc-600 rtl:rotate-180" />
          </button>
          <AutoBackupRow v-if="!isMobile && !vault.needsNewPassword" />
          <GoogleDriveRow v-if="!isMobile && !vault.needsNewPassword" />
          <button type="button" class="row cursor-pointer -outline-offset-2 hover:bg-panel-2" @click="confirmImport = true">
            <span class="row-icon"><Upload class="h-4.5 w-4.5" /></span>
            <span class="min-w-0 flex-1">
              <span class="block text-[15px] text-zinc-100">{{ t("settings.restoreBackup") }}</span>
              <span class="block text-[13px] text-zinc-500">{{ t("settings.restoreBackupDesc") }}</span>
            </span>
            <ChevronRight class="h-4.5 w-4.5 shrink-0 text-zinc-600 rtl:rotate-180" />
          </button>
        </div>
      </section>

      <section aria-labelledby="language-h">
        <h2 id="language-h" class="section-title">{{ t("language.title") }}</h2>
        <LanguagePicker />
      </section>

      <div class="panel divide-y divide-line overflow-hidden">
        <UpdatesRow v-if="!isMobile" />
        <div class="row items-start">
          <span class="row-icon"><Keyboard class="h-4.5 w-4.5" /></span>
          <div class="min-w-0 flex-1 pt-1">
            <Disclosure v-model="shortcutsOpen" :label="t('settings.keyboardShortcuts')">
              <dl class="space-y-2 text-sm">
                <div v-for="s in SHORTCUTS" :key="s.keys" class="flex items-center justify-between gap-3">
                  <dt class="text-zinc-400">{{ t(s.labelKey) }}</dt>
                  <dd><kbd dir="ltr" class="rounded-md bg-panel-3 px-1.5 py-0.5 font-mono text-xs whitespace-nowrap text-zinc-200">{{ s.keys }}</kbd></dd>
                </div>
              </dl>
            </Disclosure>
          </div>
        </div>
        <button type="button" class="row cursor-pointer -outline-offset-2 hover:bg-panel-2" @click="onLock">
          <span class="row-icon"><Lock class="h-4.5 w-4.5" /></span>
          <span class="min-w-0 flex-1 text-[15px] text-zinc-100">{{ t("settings.lockNow") }}</span>
        </button>
      </div>

      <p class="text-center text-xs text-zinc-600">{{ t("settings.footer") }}</p>
    </div>

    <ExportModal v-if="exportOpen" :backup="onExport" @close="exportOpen = false" />

    <Modal v-if="dialog === 'password'" :title="t('settings.changePassword')" @close="closeDialog">
      <div class="overflow-y-auto px-5 pt-2 pb-6 sm:px-6">
        <PasswordChangeForm @done="dialog = null" />
      </div>
    </Modal>

    <Modal v-if="dialog === 'recovery'" :title="t('settings.newRecoveryCode')" :busy="vault.busy" @close="closeDialog">
      <form class="space-y-4 overflow-y-auto px-5 pt-2 pb-6 sm:px-6" @submit.prevent="onNewRecoveryCode">
        <p class="text-sm text-zinc-400">{{ t("settings.newRecoveryBody") }}</p>
        <PasswordField v-model="recoveryPassword" :label="t('settings.currentPassword')" autocomplete="current-password" />
        <p v-if="recoveryError" class="alert-error" role="alert">{{ recoveryError }}</p>
        <button type="submit" class="btn btn-primary btn-lg w-full" :disabled="!recoveryPassword || vault.busy">
          {{ t("settings.createNewCode") }}
        </button>
      </form>
    </Modal>

    <Modal v-if="dialog === 'biometric'" :title="t('settings.biometricEnableTitle', { name: biometricName })" :busy="vault.busy" @close="closeDialog">
      <form class="space-y-4 overflow-y-auto px-5 pt-2 pb-6 sm:px-6" @submit.prevent="onEnableBiometric">
        <p class="text-sm text-zinc-400">{{ t("settings.biometricEnableBody", { name: biometricName }) }}</p>
        <PasswordField v-model="biometricPassword" :label="t('unlock.masterPassword')" autocomplete="current-password" />
        <p v-if="biometricError" class="alert-error" role="alert">{{ biometricError }}</p>
        <button type="submit" class="btn btn-primary btn-lg w-full" :disabled="!biometricPassword || vault.busy">
          {{ t("settings.turnOn") }}
        </button>
      </form>
    </Modal>

    <ConfirmDialog
      v-if="confirmImport"
      :title="t('settings.replaceVaultTitle')"
      :message="t('settings.replaceVaultMessage')"
      :confirm-label="t('settings.chooseBackup')"
      @confirm="onImport"
      @cancel="confirmImport = false"
    />
  </div>
</template>
