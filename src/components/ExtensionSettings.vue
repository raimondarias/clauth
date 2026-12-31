<script setup lang="ts">
import { onMounted, ref, watch } from "vue";
import { Puzzle } from "lucide-vue-next";
import ConfirmDialog from "./ConfirmDialog.vue";
import { useVaultStore } from "@/stores/vault";
import { toast } from "@/lib/toast";

const vault = useVaultStore();
const paired = ref<string[]>([]);
/** Browsers set up by the last "Connect browsers", or null before it. */
const connected = ref<string[] | null>(null);
const working = ref(false);
const confirmDisconnect = ref(false);

async function refresh() {
  try {
    paired.value = (await vault.extensionStatus()).browsers;
  } catch (e) {
    toast(vault.errMessage(e), "error");
  }
}

async function onConnect() {
  working.value = true;
  try {
    connected.value = await vault.connectExtension();
  } catch (e) {
    toast(vault.errMessage(e), "error");
  } finally {
    working.value = false;
  }
}

async function onDisconnect() {
  confirmDisconnect.value = false;
  try {
    await vault.disconnectExtension();
    connected.value = null;
    toast("Browsers disconnected", "success");
  } catch (e) {
    toast(vault.errMessage(e), "error");
  }
  await refresh();
}

onMounted(refresh);
// A pairing that was just answered may have added a browser. The answer is
// sent to the backend right after the request is cleared, so wait a moment.
watch(
  () => vault.pairRequest,
  (request) => {
    if (!request) setTimeout(() => void refresh(), 500);
  },
);
</script>

<template>
  <section aria-labelledby="ext-h">
    <h2 id="ext-h" class="section-title">Browser extension</h2>
    <div class="panel overflow-hidden">
      <div class="row items-start">
        <span class="row-icon"><Puzzle class="h-4.5 w-4.5" /></span>
        <div class="min-w-0 flex-1 space-y-3">
          <div>
            <p class="text-[15px] text-zinc-100">Fill passwords in your browser</p>
            <p class="text-[13px] text-zinc-500">Works while Clauth is open and unlocked</p>
          </div>

          <ol class="list-decimal space-y-1 pl-4 text-[13px] leading-relaxed text-zinc-400">
            <li>Press Connect browsers below.</li>
            <li>
              Load the <span class="font-mono text-zinc-200">extension/</span> folder of the project. Chrome: open
              <span class="font-mono break-all text-zinc-200">chrome://extensions</span>, turn on Developer mode, then Load unpacked.
              Firefox: open <span class="font-mono break-all text-zinc-200">about:debugging</span>, then Load Temporary Add-on.
            </li>
            <li>Click Connect in the extension and allow it here.</li>
          </ol>

          <button type="button" class="btn btn-secondary btn-sm" :disabled="working" @click="onConnect">Connect browsers</button>
          <p v-if="connected" class="text-[13px] text-zinc-400" role="status">
            {{ connected.length ? `Set up for ${connected.join(", ")}.` : "No supported browsers were found." }}
          </p>

          <div v-if="paired.length" class="border-t border-line pt-3">
            <p class="text-[13px] font-medium text-zinc-300">Paired browsers</p>
            <ul class="mt-1 space-y-0.5 text-[13px] break-words text-zinc-400">
              <li v-for="(name, i) in paired" :key="i">{{ name }}</li>
            </ul>
            <button type="button" class="btn btn-danger-ghost btn-sm mt-2 -ml-3" @click="confirmDisconnect = true">Disconnect all</button>
          </div>
        </div>
      </div>
    </div>

    <ConfirmDialog
      v-if="confirmDisconnect"
      title="Disconnect all browsers?"
      message="They will not be able to fill passwords until you connect and allow them again."
      confirm-label="Disconnect all"
      @confirm="onDisconnect"
      @cancel="confirmDisconnect = false"
    />
  </section>
</template>
