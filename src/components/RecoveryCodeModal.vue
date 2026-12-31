<script setup lang="ts">
import { ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { Copy, Download, KeyRound } from "lucide-vue-next";
import { useVaultStore } from "@/stores/vault";
import { copyText } from "@/lib/clipboard";
import { toast } from "@/lib/toast";
import { useDialog } from "@/lib/useDialog";

// Lives at the app root so that navigating after vault creation cannot
// unmount it before the user has seen the code.
const vault = useVaultStore();
const { t } = useI18n();
const acknowledged = ref(false);
const dialog = ref<HTMLElement | null>(null);
// No Escape handler: the code is shown once and must be acknowledged.
useDialog(dialog);

watch(
  () => vault.recoveryCode,
  () => (acknowledged.value = false),
);

async function save() {
  try {
    if (await vault.saveRecoveryCode()) toast(t("recovery.savedToast"), "success");
  } catch (e) {
    toast(vault.errMessage(e), "error");
  }
}
</script>

<template>
  <Transition name="modal">
    <div
      v-if="vault.recoveryCode"
      ref="dialog"
      class="overlay z-[70]"
      role="dialog"
      aria-modal="true"
      aria-labelledby="recovery-title"
    >
      <div class="modal-card sheet max-h-[94dvh] w-full max-w-md overflow-y-auto p-6">
        <div class="flex items-start gap-3">
          <span class="rounded-xl bg-amber2/15 p-2.5 text-amber2"><KeyRound class="h-5 w-5" /></span>
          <div>
            <h2 id="recovery-title" class="text-base font-semibold text-zinc-50">{{ t("recovery.title") }}</h2>
            <p class="mt-0.5 text-sm text-zinc-400">
              <i18n-t keypath="recovery.body">
                <template #strong><strong class="text-zinc-200">{{ t("recovery.only") }}</strong></template>
              </i18n-t>
            </p>
          </div>
        </div>

        <div class="mt-4 rounded-xl bg-panel-2 px-4 py-3.5 shadow-surface">
          <p class="font-mono text-[13px] leading-relaxed break-all text-zinc-100 select-all" dir="ltr">{{ vault.recoveryCode }}</p>
        </div>

        <div class="mt-3 flex gap-2">
          <button class="btn btn-secondary flex-1" @click="copyText(vault.recoveryCode!, t('copy.recoveryCodeCopied'))">
            <Copy class="h-4 w-4" /> {{ t("common.copy") }}
          </button>
          <button class="btn btn-secondary flex-1" @click="save">
            <Download class="h-4 w-4" /> {{ t("recovery.saveToFile") }}
          </button>
        </div>

        <label class="mt-4 flex cursor-pointer items-start gap-2.5 text-sm text-zinc-300">
          <input v-model="acknowledged" type="checkbox" class="checkbox mt-0.5" />
          {{ t("recovery.savedAck") }}
        </label>

        <button
          class="btn btn-primary mt-5 w-full rounded-xl px-4 py-3"
          :disabled="!acknowledged"
          @click="vault.dismissRecoveryCode()"
        >
          {{ t("recovery.continue") }}
        </button>
      </div>
    </div>
  </Transition>
</template>
