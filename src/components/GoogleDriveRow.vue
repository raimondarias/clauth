<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import { Cloud, Loader2 } from "lucide-vue-next";
import { useVaultStore } from "@/stores/vault";
import { toast } from "@/lib/toast";
import { formatDateTime } from "@/lib/i18n";
import { translateError } from "@/lib/errors";
import type { GoogleAction } from "@/lib/api";
import type { GoogleStatus } from "@/lib/types";
import Modal from "./Modal.vue";
import DriveRestore from "./DriveRestore.vue";

const vault = useVaultStore();
const { t } = useI18n();
const status = ref<GoogleStatus | null>(null);
const working = ref<GoogleAction | null>(null);
let poll: ReturnType<typeof setTimeout> | undefined;
let gone = false;
const restoreOpen = ref(false);

const lastText = computed(() => {
  if (status.value?.syncing) return t("google.saving");
  const at = status.value?.last_success;
  return at ? t("google.lastBackup", { date: formatDateTime(at) }) : t("google.noneYet");
});

// Uploads run in the background after a save, so ask again until it is done.
function show(next: GoogleStatus) {
  status.value = next;
  clearTimeout(poll);
  if (next.syncing && !gone) poll = setTimeout(() => void refresh(), 2_000);
}

async function refresh() {
  try {
    show(await vault.google("google_status"));
  } catch (e) {
    toast(vault.errMessage(e), "error");
  }
}

async function run(action: GoogleAction) {
  if (working.value) return;
  working.value = action;
  try {
    show(await vault.google(action));
  } catch (e) {
    const message = vault.errMessage(e);
    if (message !== t("errors.googleSignInCancelled")) toast(message, "error");
    await refresh();
  } finally {
    working.value = null;
  }
}

onMounted(refresh);
onUnmounted(() => {
  gone = true;
  clearTimeout(poll);
  if (working.value === "google_connect") void vault.cancelGoogleSignIn();
});
</script>

<template>
  <div v-if="status?.configured" class="row items-start">
    <span class="row-icon"><Cloud class="h-4.5 w-4.5" /></span>
    <div class="min-w-0 flex-1">
      <p class="text-[15px] text-zinc-100">{{ t("google.title") }}</p>
      <template v-if="status.email">
        <p class="text-[13px] break-all text-zinc-400" dir="ltr">{{ status.email }}</p>
        <p class="text-[13px] text-zinc-500" role="status">{{ lastText }}</p>
      </template>
      <p v-else class="text-[13px] text-zinc-500">{{ t("google.description") }}</p>
      <p v-if="status.last_error" class="mt-1 text-[13px] text-amber2" role="status">{{ translateError(status.last_error) }}</p>

      <div class="mt-3 flex flex-wrap gap-2">
        <template v-if="working === 'google_connect'">
          <span class="flex items-center gap-2 text-[13px] text-zinc-400">
            <Loader2 class="h-4 w-4 animate-spin" /> {{ t("google.finishSignIn") }}
          </span>
          <button type="button" class="btn btn-ghost btn-sm" @click="vault.cancelGoogleSignIn()">{{ t("common.cancel") }}</button>
        </template>
        <template v-else-if="status.email">
          <button type="button" class="btn btn-secondary btn-sm" :disabled="!!working || status.syncing" @click="run('google_backup_now')">
            {{ t("google.backupNow") }}
          </button>
          <button type="button" class="btn btn-secondary btn-sm" :disabled="!!working || status.syncing" @click="restoreOpen = true">
            {{ t("driveRestore.restore") }}
          </button>
          <button type="button" class="btn btn-ghost btn-sm" :disabled="!!working" @click="run('google_disconnect')">{{ t("google.disconnect") }}</button>
        </template>
        <button v-else type="button" class="btn btn-secondary btn-sm" :disabled="!!working" @click="run('google_connect')">
          {{ t("google.signIn") }}
        </button>
      </div>
      <p v-if="status.email" class="mt-2 text-xs text-zinc-600">{{ t("google.disconnectNote") }}</p>
    </div>

    <Modal v-if="restoreOpen" :title="t('driveRestore.restoreFromDrive')" @close="restoreOpen = false">
      <DriveRestore replace class="overflow-y-auto px-5 pt-2 pb-6 sm:px-6" />
    </Modal>
  </div>
</template>
