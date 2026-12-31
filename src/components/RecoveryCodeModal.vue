<script setup lang="ts">
import { ref, watch } from "vue";
import { Copy, Download, KeyRound } from "lucide-vue-next";
import { useVaultStore } from "@/stores/vault";
import { copyText } from "@/lib/clipboard";
import { toast } from "@/lib/toast";
import { useDialog } from "@/lib/useDialog";

// Lives at the app root so that navigating after vault creation cannot
// unmount it before the user has seen the code.
const vault = useVaultStore();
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
    if (await vault.saveRecoveryCode()) toast("Recovery code saved", "success");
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
      class="fixed inset-0 z-[70] flex items-end justify-center bg-black/70 backdrop-blur-sm sm:items-center sm:p-4"
      role="dialog"
      aria-modal="true"
      aria-labelledby="recovery-title"
    >
      <div class="modal-card w-full max-w-md rounded-t-2xl border border-line-2 bg-panel p-6 shadow-pop sm:rounded-2xl">
        <div class="flex items-start gap-3">
          <span class="rounded-xl bg-amber2/15 p-2.5 text-amber2"><KeyRound class="h-5 w-5" /></span>
          <div>
            <h2 id="recovery-title" class="text-base font-semibold text-zinc-50">Save your recovery code</h2>
            <p class="mt-0.5 text-sm text-zinc-400">
              The <strong class="text-zinc-200">only</strong> way back in without your password. It is shown once.
            </p>
          </div>
        </div>

        <div class="mt-4 rounded-xl border border-line bg-panel-2 px-4 py-3.5">
          <p class="font-mono text-[13px] leading-relaxed break-all text-zinc-100 select-all">{{ vault.recoveryCode }}</p>
        </div>

        <div class="mt-3 flex gap-2">
          <button class="btn btn-secondary flex-1" @click="copyText(vault.recoveryCode!, 'Recovery code copied')">
            <Copy class="h-4 w-4" /> Copy
          </button>
          <button class="btn btn-secondary flex-1" @click="save">
            <Download class="h-4 w-4" /> Save to file
          </button>
        </div>

        <label class="mt-4 flex cursor-pointer items-start gap-2.5 text-sm text-zinc-300">
          <input v-model="acknowledged" type="checkbox" class="checkbox mt-0.5" />
          I saved it somewhere safe
        </label>

        <button
          class="btn btn-primary mt-5 w-full rounded-xl px-4 py-3"
          :disabled="!acknowledged"
          @click="vault.dismissRecoveryCode()"
        >
          Continue
        </button>
      </div>
    </div>
  </Transition>
</template>
