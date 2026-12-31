<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { FolderSync } from "lucide-vue-next";
import { useVaultStore } from "@/stores/vault";
import { toast } from "@/lib/toast";
import type { AutoBackupStatus } from "@/lib/types";

const vault = useVaultStore();
const status = ref<AutoBackupStatus | null>(null);
const working = ref(false);

const lastText = computed(() => {
  const at = status.value?.last_success;
  return at
    ? `Last backup ${new Date(at * 1000).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" })}`
    : "No backup made yet";
});

async function run(action: () => Promise<AutoBackupStatus | null>) {
  if (working.value) return;
  working.value = true;
  try {
    status.value = (await action()) ?? status.value;
  } catch (e) {
    toast(vault.errMessage(e), "error");
  } finally {
    working.value = false;
  }
}

function choose() {
  return run(async () => {
    const folder = await vault.pickBackupFolder();
    return folder ? vault.setAutoBackup(folder) : null;
  });
}

onMounted(() => run(() => vault.autoBackupStatus()));
</script>

<template>
  <div class="row items-start">
    <span class="row-icon"><FolderSync class="h-4.5 w-4.5" /></span>
    <div class="min-w-0 flex-1">
      <p class="text-[15px] text-zinc-100">Automatic backup</p>
      <template v-if="status?.folder">
        <p class="text-[13px] break-all text-zinc-400">{{ status.folder }}</p>
        <p class="text-[13px] text-zinc-500">{{ lastText }}</p>
      </template>
      <p v-else class="text-[13px] text-zinc-500">
        Pick a folder synced by iCloud Drive, Google Drive or Dropbox and a locked copy is saved there after every change
      </p>
      <p v-if="status?.last_error" class="mt-1 text-[13px] text-amber2" role="status">{{ status.last_error }}</p>
      <p class="mt-1 text-xs text-zinc-600">A backup opens with the password it was made with.</p>
      <div class="mt-3 flex flex-wrap gap-2">
        <button type="button" class="btn btn-secondary btn-sm" :disabled="working" @click="choose">
          {{ status?.folder ? "Change folder" : "Choose folder" }}
        </button>
        <button v-if="status?.folder" type="button" class="btn btn-ghost btn-sm" :disabled="working" @click="run(() => vault.setAutoBackup(null))">
          Turn off
        </button>
      </div>
    </div>
  </div>
</template>
