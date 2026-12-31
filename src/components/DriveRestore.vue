<script setup lang="ts">
import { onMounted, onUnmounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import { Cloud, Loader2 } from "lucide-vue-next";
import { useVaultStore } from "@/stores/vault";
import { toast } from "@/lib/toast";
import { formatDateTimeString } from "@/lib/i18n";
import type { DriveRestoreList } from "@/lib/types";

const emit = defineEmits<{ restored: [] }>();
const vault = useVaultStore();
const { t } = useI18n();
const configured = ref(false);
const signingIn = ref(false);
const restoring = ref(false);
const list = ref<DriveRestoreList | null>(null);
const error = ref("");

const when = (time: string) => formatDateTimeString(time);

async function signIn() {
  error.value = "";
  signingIn.value = true;
  try {
    list.value = await vault.listDriveBackups();
  } catch (e) {
    const message = vault.errMessage(e);
    if (message !== t("errors.googleSignInCancelled")) error.value = message;
  } finally {
    signingIn.value = false;
  }
}

async function restore(id: string) {
  if (restoring.value) return;
  error.value = "";
  restoring.value = true;
  try {
    await vault.restoreDriveBackup(id);
    emit("restored");
    toast(t("driveRestore.restoredToast"), "success");
  } catch (e) {
    error.value = vault.errMessage(e);
  } finally {
    restoring.value = false;
  }
}

onMounted(async () => {
  configured.value = (await vault.google("google_status").catch(() => null))?.configured ?? false;
});
onUnmounted(() => {
  if (signingIn.value) void vault.cancelGoogleSignIn();
});
</script>

<template>
  <div v-if="configured" class="space-y-2">
    <p v-if="error" class="alert-error" role="alert">{{ error }}</p>

    <template v-if="signingIn">
      <p class="flex items-center justify-center gap-2 text-sm text-zinc-400">
        <Loader2 class="h-4 w-4 animate-spin" /> {{ t("google.finishSignIn") }}
      </p>
      <button type="button" class="btn btn-ghost w-full" @click="vault.cancelGoogleSignIn()">{{ t("common.cancel") }}</button>
    </template>

    <template v-else-if="list">
      <p class="text-center text-xs break-all text-zinc-500" dir="ltr">{{ list.email }}</p>
      <p v-if="!list.backups.length" class="text-center text-sm text-zinc-400">{{ t("driveRestore.noBackups") }}</p>
      <ul v-else class="panel max-h-56 divide-y divide-line overflow-y-auto">
        <li v-for="backup in list.backups" :key="backup.id">
          <button type="button" class="row cursor-pointer -outline-offset-2 hover:bg-panel-2" :disabled="restoring" @click="restore(backup.id)">
            <Cloud class="h-4 w-4 shrink-0 text-zinc-400" />
            <span class="text-sm text-zinc-100">{{ when(backup.modified_time) }}</span>
          </button>
        </li>
      </ul>
      <button type="button" class="btn btn-ghost w-full" :disabled="restoring" @click="list = null">{{ t("common.back") }}</button>
    </template>

    <button v-else type="button" class="btn btn-ghost w-full" @click="signIn">
      <Cloud class="h-4 w-4" /> {{ t("driveRestore.restoreFromDrive") }}
    </button>
  </div>
</template>
