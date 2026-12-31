<script setup lang="ts">
import { onMounted, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { Puzzle } from "lucide-vue-next";
import ConfirmDialog from "./ConfirmDialog.vue";
import Switch from "./Switch.vue";
import { useVaultStore } from "@/stores/vault";
import { toast } from "@/lib/toast";

const vault = useVaultStore();
const { t } = useI18n();
const paired = ref<string[]>([]);
/** Browsers set up by the last "Connect browsers", or null before it. */
const connected = ref<string[] | null>(null);
const working = ref(false);
const confirmDisconnect = ref(false);
const fullAccess = ref(true);

async function refresh() {
  try {
    const status = await vault.extensionStatus();
    paired.value = status.browsers;
    fullAccess.value = status.fullAccess;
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

async function onFullAccess(enabled: boolean) {
  try {
    await vault.setExtensionFullAccess(enabled);
    fullAccess.value = enabled;
  } catch (e) {
    toast(vault.errMessage(e), "error");
  }
}

async function onDisconnect() {
  confirmDisconnect.value = false;
  try {
    await vault.disconnectExtension();
    connected.value = null;
    toast(t("extension.disconnectedToast"), "success");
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
    <h2 id="ext-h" class="section-title">{{ t("extension.title") }}</h2>
    <div class="panel overflow-hidden">
      <div class="row items-start">
        <span class="row-icon"><Puzzle class="h-4.5 w-4.5" /></span>
        <div class="min-w-0 flex-1 space-y-3">
          <div>
            <p class="text-[15px] text-zinc-100">{{ t("extension.fillInBrowser") }}</p>
            <p class="text-[13px] text-zinc-500">{{ t("extension.worksWhile") }}</p>
          </div>

          <ol class="list-decimal space-y-1 ps-4 text-[13px] leading-relaxed text-zinc-400">
            <li>{{ t("extension.step1") }}</li>
            <li>
              <i18n-t keypath="extension.step2">
                <template #file><span class="font-mono break-all text-zinc-200">Clauth-extension.zip</span></template>
                <template #extensions><span class="font-mono break-all text-zinc-200">chrome://extensions</span></template>
                <template #about><span class="font-mono break-all text-zinc-200">about:debugging</span></template>
              </i18n-t>
            </li>
            <li>{{ t("extension.step3") }}</li>
          </ol>

          <button type="button" class="btn btn-secondary btn-sm" :disabled="working" @click="onConnect">{{ t("extension.connectBrowsers") }}</button>
          <p v-if="connected" class="text-[13px] text-zinc-400" role="status">
            {{ connected.length ? t("extension.setUpFor", { browsers: connected.join(", ") }) : t("extension.noBrowsers") }}
          </p>

          <div class="flex items-center gap-3 border-t border-line pt-3">
            <div class="min-w-0 flex-1">
              <p class="text-[13px] font-medium text-zinc-300">{{ t("extension.fullAccess") }}</p>
              <p class="text-[13px] text-zinc-500">{{ t("extension.fullAccessHint") }}</p>
            </div>
            <Switch :model-value="fullAccess" :label="t('extension.fullAccess')" @update:model-value="onFullAccess" />
          </div>

          <div v-if="paired.length" class="border-t border-line pt-3">
            <p class="text-[13px] font-medium text-zinc-300">{{ t("extension.pairedBrowsers") }}</p>
            <ul class="mt-1 space-y-0.5 text-[13px] break-words text-zinc-400">
              <li v-for="(name, i) in paired" :key="i">{{ name }}</li>
            </ul>
            <button type="button" class="btn btn-danger-ghost btn-sm mt-2 -ms-3" @click="confirmDisconnect = true">{{ t("extension.disconnectAll") }}</button>
          </div>
        </div>
      </div>
    </div>

    <ConfirmDialog
      v-if="confirmDisconnect"
      :title="t('extension.disconnectTitle')"
      :message="t('extension.disconnectMessage')"
      :confirm-label="t('extension.disconnectAll')"
      @confirm="onDisconnect"
      @cancel="confirmDisconnect = false"
    />
  </section>
</template>
