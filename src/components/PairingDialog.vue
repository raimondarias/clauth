<script setup lang="ts">
import { ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { useVaultStore } from "@/stores/vault";
import { useDialog } from "@/lib/useDialog";
import { formatCode } from "@/lib/format";
import { toast } from "@/lib/toast";

const vault = useVaultStore();
const { t } = useI18n();
const dialog = ref<HTMLElement | null>(null);
// The first button, "Don't allow", gets the focus.
useDialog(dialog, { onEscape: () => void decide(false) });

async function decide(allow: boolean) {
  try {
    await vault.decidePair(allow);
    if (allow) toast(t("pair.connectedToast"), "success");
  } catch (e) {
    toast(vault.errMessage(e), "error");
  }
}

watch(
  () => vault.unlocked,
  (unlocked) => {
    if (unlocked) void vault.checkPendingPair();
  },
  { immediate: true },
);
</script>

<template>
  <div v-if="vault.unlocked && vault.pairRequest" class="overlay anim-fade z-[70]">
    <div
      ref="dialog"
      class="anim-pop sheet w-full max-w-sm p-6 text-center"
      role="alertdialog"
      aria-modal="true"
      aria-labelledby="pair-title"
      aria-describedby="pair-code pair-message"
    >
      <h2 id="pair-title" class="text-base font-semibold break-words text-zinc-50">{{ t("pair.title", { browser: vault.pairRequest.browser }) }}</h2>
      <p id="pair-code" class="totp-digit my-5 font-mono text-4xl font-semibold text-accent-2" dir="ltr">{{ formatCode(vault.pairRequest.code) }}</p>
      <p id="pair-message" class="text-sm leading-relaxed text-zinc-400">
        {{ t("pair.message") }}
      </p>
      <div class="mt-6 grid grid-cols-2 gap-2">
        <button type="button" class="btn btn-secondary btn-lg" @click="decide(false)">{{ t("pair.deny") }}</button>
        <button type="button" class="btn btn-primary btn-lg" @click="decide(true)">{{ t("pair.allow") }}</button>
      </div>
    </div>
  </div>
</template>
