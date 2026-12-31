<script setup lang="ts">
import { computed, ref } from "vue";
import { useI18n } from "vue-i18n";
import { Loader2 } from "lucide-vue-next";
import Modal from "./Modal.vue";
import PasswordField from "./PasswordField.vue";
import { useVaultStore } from "@/stores/vault";
import { MIN_MASTER_PASSWORD_LENGTH } from "@/lib/strength";
import { toast } from "@/lib/toast";
import { formatNumber } from "@/lib/i18n";

const props = defineProps<{ backup: () => unknown }>();
const emit = defineEmits<{ close: [] }>();
const vault = useVaultStore();
const { t } = useI18n();

const FORMATS = computed(() => [
  { value: "backup" as const, label: t("export.formatBackup"), hint: t("export.backupHint") },
  { value: "pgp" as const, label: t("export.formatPgp"), hint: t("export.pgpHint") },
  { value: "csv" as const, label: t("export.formatCsv"), hint: t("export.csvHint") },
]);

const format = ref<"backup" | "pgp" | "csv">("backup");
const password = ref("");
const passphrase = ref("");
const confirm = ref("");
const error = ref("");
const working = ref(false);

const ready = computed(() => {
  if (working.value) return false;
  if (format.value === "backup") return true;
  if (!password.value) return false;
  return format.value === "csv" || (passphrase.value.length >= MIN_MASTER_PASSWORD_LENGTH && passphrase.value === confirm.value);
});

async function onSubmit() {
  if (!ready.value) return;
  error.value = "";
  working.value = true;
  try {
    if (format.value === "backup") {
      await props.backup();
      emit("close");
    } else if (await vault.exportPlain(format.value, password.value, format.value === "pgp" ? passphrase.value : null)) {
      toast(t("export.savedToast"), "success");
      emit("close");
    }
  } catch (e) {
    error.value = vault.errMessage(e);
  } finally {
    working.value = false;
  }
}
</script>

<template>
  <Modal :title="t('export.title')" :busy="working" @close="!working && emit('close')">
    <form class="space-y-4 overflow-y-auto px-5 pt-2 pb-5 sm:px-6" @submit.prevent="onSubmit">
      <p v-if="error" class="alert-error" role="alert">{{ error }}</p>

      <fieldset class="space-y-2">
        <legend class="field-label">{{ t("export.format") }}</legend>
        <label
          v-for="f in FORMATS"
          :key="f.value"
          class="flex cursor-pointer gap-3 rounded-xl border px-3.5 py-3 transition-colors"
          :class="format === f.value ? 'border-accent bg-accent-soft' : 'border-line hover:border-line-2'"
        >
          <input v-model="format" type="radio" name="export-format" :value="f.value" class="mt-1 accent-[#6f66f6]" @change="error = ''" />
          <span>
            <span class="block text-sm font-medium text-zinc-100">{{ f.label }}</span>
            <span class="block text-[13px] text-zinc-400">{{ f.hint }}</span>
          </span>
        </label>
      </fieldset>

      <p v-if="format === 'csv'" class="rounded-xl bg-amber2/10 px-3.5 py-3 text-sm text-amber2">
        {{ t("export.csvWarning") }}
      </p>

      <template v-if="format === 'pgp'">
        <PasswordField v-model="passphrase" :label="t('export.passphraseLabel')" autocomplete="new-password" :placeholder="t('export.atLeastChars', { count: formatNumber(MIN_MASTER_PASSWORD_LENGTH) })" />
        <PasswordField v-model="confirm" :label="t('unlock.repeatIt')" autocomplete="new-password" />
      </template>

      <PasswordField v-if="format !== 'backup'" v-model="password" :label="t('export.masterPassword')" autocomplete="current-password" />

      <button type="submit" class="btn btn-primary btn-lg w-full" :disabled="!ready">
        <Loader2 v-if="working" class="h-4 w-4 animate-spin" />
        {{ working ? t("export.exporting") : t("export.exportButton") }}
      </button>
    </form>
  </Modal>
</template>
