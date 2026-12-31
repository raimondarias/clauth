<script setup lang="ts">
import { computed, ref } from "vue";
import { useI18n } from "vue-i18n";
import { ChevronRight, FileSpreadsheet, FileUp, ShieldCheck, FileText, Loader2, Mail, TriangleAlert } from "lucide-vue-next";
import Modal from "./Modal.vue";
import PasswordField from "./PasswordField.vue";
import { useVaultStore } from "@/stores/vault";
import { useUiStore } from "@/stores/ui";
import { toast } from "@/lib/toast";
import { translateError } from "@/lib/errors";
import { formatNumber } from "@/lib/i18n";

const emit = defineEmits<{ close: [] }>();
const vault = useVaultStore();
const ui = useUiStore();
const { t } = useI18n();

const sources = computed(() => [
  { id: "proton" as const, label: "Proton Pass", desc: t("import.protonDesc"), icon: Mail },
  { id: "csv" as const, label: t("import.csvLabel"), desc: t("import.csvDesc"), icon: FileSpreadsheet },
  { id: "totp" as const, label: t("import.totpLabel"), desc: t("import.totpDesc"), icon: ShieldCheck },
]);

const source = ref<"proton" | "csv" | "totp" | null>(null);
const passphrase = ref("");
const totpText = ref("");
const busy = ref(false);
const result = ref<{ added: number; skipped: number; warnings: string[] } | null>(null);
const fromFile = ref(false);

const title = computed(() => sources.value.find((s) => s.id === source.value)?.label ?? t("import.title"));
const warnings = computed(() => result.value?.warnings.map((w) => translateError(w)) ?? []);

function close() {
  if (!busy.value) emit("close");
}

function choose(next: typeof source.value) {
  if (busy.value) return;
  source.value = next;
  passphrase.value = "";
  result.value = null;
}

function scanInstead() {
  emit("close");
  ui.openEditor({ item: null, kind: "totp" });
}

async function runFile() {
  busy.value = true;
  result.value = null;
  try {
    result.value = await vault.importFromFile(passphrase.value || undefined);
    fromFile.value = true;
    if (result.value) passphrase.value = "";
  } catch (e) {
    passphrase.value = "";
    toast(vault.errMessage(e), "error");
  } finally {
    busy.value = false;
  }
}

async function runTotp() {
  busy.value = true;
  result.value = null;
  try {
    result.value = await vault.importTotpText(totpText.value);
    fromFile.value = false;
  } catch (e) {
    toast(vault.errMessage(e), "error");
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <Modal :title="title" :back="!!source" :busy="busy" @close="close" @back="choose(null)">
    <div class="min-h-0 space-y-4 overflow-y-auto px-5 pt-2 pb-6 sm:px-6">
      <template v-if="!source">
        <p class="text-sm text-zinc-400">{{ t("import.whereNow") }}</p>
        <button
          v-for="s in sources"
          :key="s.id"
          type="button"
          class="lift flex w-full items-center gap-4 rounded-2xl bg-panel-2 p-4 text-start shadow-surface hover:bg-panel-3"
          @click="choose(s.id)"
        >
          <span class="flex h-11 w-11 shrink-0 items-center justify-center rounded-xl bg-accent-soft text-accent-2">
            <component :is="s.icon" class="h-5 w-5" />
          </span>
          <span class="min-w-0 flex-1">
            <span class="block text-[15px] font-semibold text-zinc-50">{{ s.label }}</span>
            <span class="block text-[13px] text-zinc-400">{{ s.desc }}</span>
          </span>
          <ChevronRight class="h-5 w-5 shrink-0 text-zinc-600 rtl:rotate-180" />
        </button>
      </template>

      <template v-else-if="source !== 'totp'">
        <p class="text-sm leading-relaxed text-zinc-400">
          {{ source === "proton" ? t("import.protonInstr") : t("import.csvInstr") }}
        </p>
        <PasswordField
          v-if="source === 'proton'"
          v-model="passphrase"
          :label="t('import.exportPassphrase')"
          :placeholder="t('import.onlyIfSet')"
          autocomplete="off"
        />
        <button class="btn btn-primary btn-lg w-full" :disabled="busy" @click="runFile">
          <Loader2 v-if="busy" class="h-4 w-4 animate-spin" />
          <FileUp v-else class="h-4 w-4" />
          {{ busy ? t("import.importing") : t("import.chooseFile") }}
        </button>
        <p class="text-xs text-zinc-500">{{ t("import.securityNote") }}</p>
      </template>

      <template v-else>
        <p class="text-sm leading-relaxed text-zinc-400">
          {{ t("import.totpInstr") }}
        </p>
        <button type="button" class="btn btn-primary btn-lg w-full" :disabled="busy" @click="scanInstead">{{ t("import.addQr") }}</button>
        <div>
          <label class="field-label" for="totp-import">{{ t("import.pasteLabel") }}</label>
          <textarea
            id="totp-import"
            v-model="totpText"
            dir="ltr"
            rows="4"
            class="field field-mono text-xs"
            :placeholder="t('import.totpPlaceholder')"
            spellcheck="false"
            autocomplete="off"
          />
        </div>
        <button class="btn btn-secondary w-full" :disabled="busy || !totpText.trim()" @click="runTotp">
          <Loader2 v-if="busy" class="h-4 w-4 animate-spin" />
          {{ busy ? t("import.importing") : t("import.importCodes") }}
        </button>
      </template>

      <div v-if="result" class="rounded-xl bg-panel-2 px-4 py-3 text-sm break-words shadow-surface" role="status">
        <p class="flex flex-wrap items-center gap-2 font-medium text-zinc-100">
          <FileText class="h-4 w-4 shrink-0 text-mint" />
          {{ t("import.added", { count: formatNumber(result.added) }, result.added) }}
          <span v-if="result.skipped" class="font-normal text-zinc-500">· {{ t("import.skipped", { count: formatNumber(result.skipped) }) }}</span>
        </p>
        <ul v-if="warnings.length" class="mt-2 max-h-40 space-y-1 overflow-y-auto text-xs text-amber2">
          <li v-for="(w, i) in warnings" :key="i" dir="auto">{{ w }}</li>
        </ul>
      </div>

      <p v-if="result && fromFile" class="flex items-start gap-2 rounded-xl bg-amber2/10 px-3.5 py-3 text-sm text-amber2">
        <TriangleAlert class="mt-0.5 h-4 w-4 shrink-0" />
        {{ t("import.warningFile") }}
      </p>

      <button v-if="result" class="btn btn-secondary w-full" :disabled="busy" @click="close">{{ t("common.done") }}</button>
    </div>
  </Modal>
</template>
