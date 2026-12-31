<script lang="ts">
import type { TotpConfig } from "@/lib/types";

export interface TotpDraft {
  name: string;
  config: TotpConfig;
}
</script>

<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import jsQR from "jsqr";
import { ImageUp, KeyRound, Loader2 } from "lucide-vue-next";
import CountdownRing from "./CountdownRing.vue";
import Disclosure from "./Disclosure.vue";
import ItemAvatar from "./ItemAvatar.vue";
import { useVaultStore } from "@/stores/vault";
import { base32Decode, totpNow } from "@/lib/totp";
import { translateError } from "@/lib/errors";
import { formatCode } from "@/lib/format";
import { isMac } from "@/lib/shortcuts";
import type { TotpAlgorithm, TotpNow } from "@/lib/types";

const props = withDefaults(
  defineProps<{ defaultName?: string; defaultAccount?: string; submitLabel?: string; busy?: boolean }>(),
  { defaultName: "", defaultAccount: "", submitLabel: "", busy: false },
);
const emit = defineEmits<{
  submit: [draft: TotpDraft];
  draft: [draft: TotpDraft | null];
  dirty: [dirty: boolean];
  /** A Google Authenticator export was imported as separate items. */
  migrated: [];
}>();

const vault = useVaultStore();
const { t } = useI18n();

const submitText = computed(() => props.submitLabel || t("common.add"));

const mode = ref<"scan" | "key">("scan");
/** Filled from a QR code or an otpauth:// link. */
const scanned = ref<TotpConfig | null>(null);
const name = ref("");
const key = ref("");
const digits = ref(6);
const period = ref(30);
const algorithm = ref<TotpAlgorithm>("SHA1");
const advanced = ref(false);
const error = ref("");
const reading = ref(false);
const dragging = ref(false);
const fileInput = ref<HTMLInputElement | null>(null);

const cleanKey = computed(() => key.value.replace(/[\s-]/g, "").toUpperCase().replace(/=+$/, ""));
const keyProblem = computed(() => {
  if (!cleanKey.value || cleanKey.value.startsWith("OTPAUTH:")) return "";
  if (!/^[A-Z2-7]+$/.test(cleanKey.value)) return t("totp.keyProblem");
  return "";
});

const draft = computed<TotpDraft | null>(() => {
  if (scanned.value) {
    const c = scanned.value;
    const label = name.value.trim() || c.issuer || props.defaultName || c.account;
    return { name: label, config: { ...c, issuer: c.issuer || label, account: c.account || props.defaultAccount } };
  }
  if (mode.value !== "key" || keyProblem.value || cleanKey.value.length < 8) return null;
  if (!base32Decode(cleanKey.value).length) return null;
  const label = name.value.trim() || props.defaultName;
  return {
    name: label,
    config: {
      secret: cleanKey.value,
      issuer: label,
      account: props.defaultAccount,
      digits: Number(digits.value) || 6,
      period: Math.max(Math.round(Number(period.value)) || 30, 1),
      algorithm: algorithm.value,
    },
  };
});

const preview = ref<TotpNow | null>(null);
async function refreshPreview() {
  const current = draft.value;
  try {
    const next = current ? await totpNow(current.config) : null;
    if (draft.value === current) preview.value = next;
  } catch {
    preview.value = null;
  }
}

watch(draft, (d) => {
  emit("draft", d);
  void refreshPreview();
});
watch(
  () => !!(scanned.value || key.value),
  (dirty) => emit("dirty", dirty),
);

/** Reads an otpauth:// link or a Google Authenticator export. */
async function useText(text: string) {
  error.value = "";
  const value = text.trim();
  try {
    if (value.toLowerCase().startsWith("otpauth-migration://")) {
      const result = await vault.importTotpText(value);
      if (result.added) emit("migrated");
      else error.value = result.warnings[0] ? translateError(result.warnings[0]) : t("totp.nothingNew");
      return;
    }
    if (!value.toLowerCase().startsWith("otpauth://")) {
      error.value = t("totp.notSetupCode");
      return;
    }
    const config = await vault.parseOtpauth(value);
    scanned.value = config;
    name.value = config.issuer || props.defaultName || config.account;
    key.value = "";
  } catch (e) {
    error.value = vault.errMessage(e);
  }
}

/** Tries a few sizes: large screenshots and tight crops both need help. */
function findQr(bitmap: ImageBitmap): string | null {
  const longest = Math.max(bitmap.width, bitmap.height);
  const sizes = new Set([Math.min(longest, 1600), Math.min(longest, 1000), Math.min(longest, 3200), 600]);
  const canvas = document.createElement("canvas");
  const ctx = canvas.getContext("2d", { willReadFrequently: true });
  if (!ctx) return null;
  for (const size of sizes) {
    const width = Math.max(Math.round((bitmap.width * size) / longest), 1);
    const height = Math.max(Math.round((bitmap.height * size) / longest), 1);
    for (const margin of [0, Math.round(size * 0.08)]) {
      canvas.width = width + margin * 2;
      canvas.height = height + margin * 2;
      // Transparent images would otherwise turn black.
      ctx.fillStyle = "#fff";
      ctx.fillRect(0, 0, canvas.width, canvas.height);
      ctx.drawImage(bitmap, margin, margin, width, height);
      const image = ctx.getImageData(0, 0, canvas.width, canvas.height);
      const found = jsQR(image.data, image.width, image.height, { inversionAttempts: "attemptBoth" });
      if (found?.data) return found.data;
    }
  }
  return null;
}

async function useImage(file: Blob) {
  if (reading.value) return;
  error.value = "";
  reading.value = true;
  try {
    // Let the spinner paint before the decoder takes over the thread.
    await new Promise((resolve) => setTimeout(resolve, 30));
    const bitmap = await createImageBitmap(file);
    const text = findQr(bitmap);
    bitmap.close();
    if (text) await useText(text);
    else error.value = t("totp.noQr");
  } catch {
    error.value = t("totp.unreadable");
  } finally {
    reading.value = false;
  }
}

function onFile(event: Event) {
  const input = event.target as HTMLInputElement;
  const file = input.files?.[0];
  input.value = "";
  if (file) void useImage(file);
}

function onDrop(event: DragEvent) {
  event.preventDefault();
  dragging.value = false;
  const file = event.dataTransfer?.files[0];
  if (file) void useImage(file);
  else {
    const text = event.dataTransfer?.getData("text/plain");
    if (text) void useText(text);
  }
}

function onPaste(event: ClipboardEvent) {
  const image = [...(event.clipboardData?.items ?? [])].find((i) => i.type.startsWith("image/"))?.getAsFile();
  if (image) {
    event.preventDefault();
    void useImage(image);
    return;
  }
  // Text pasted into a field stays there.
  if ((event.target as HTMLElement).closest?.("input, textarea")) return;
  const text = event.clipboardData?.getData("text/plain");
  if (text?.trim().toLowerCase().startsWith("otpauth")) {
    event.preventDefault();
    void useText(text);
  }
}

watch(key, (value) => {
  if (value.trim().toLowerCase().startsWith("otpauth")) void useText(value);
  else error.value = "";
});

function submit() {
  if (draft.value && !props.busy) emit("submit", draft.value);
}

function reset() {
  scanned.value = null;
  name.value = "";
  key.value = "";
  error.value = "";
  preview.value = null;
}

/** A file dropped next to the drop zone must not replace the app. */
function swallow(event: DragEvent) {
  event.preventDefault();
}

let timer: ReturnType<typeof setInterval> | null = null;
onMounted(() => {
  document.addEventListener("paste", onPaste);
  window.addEventListener("dragover", swallow);
  window.addEventListener("drop", swallow);
  timer = setInterval(() => void refreshPreview(), 1000);
});
onBeforeUnmount(() => {
  document.removeEventListener("paste", onPaste);
  window.removeEventListener("dragover", swallow);
  window.removeEventListener("drop", swallow);
  if (timer) clearInterval(timer);
});
</script>

<template>
  <div class="space-y-4" @keydown.enter="($event.target as HTMLElement).tagName === 'INPUT' && ($event.preventDefault(), submit())">
    <template v-if="!scanned && mode === 'scan'">
      <button
        type="button"
        class="flex w-full cursor-pointer flex-col items-center gap-3 rounded-2xl border-2 border-dashed px-5 py-8 text-center transition-all duration-200 ease-soft"
        :class="dragging ? 'scale-[1.01] border-accent bg-accent-soft' : 'border-line-2 bg-panel-2/60 hover:border-accent/60 hover:bg-panel-2'"
        @click="fileInput?.click()"
        @dragover.prevent="dragging = true"
        @dragleave="dragging = false"
        @drop.stop="onDrop"
      >
        <span class="flex h-14 w-14 items-center justify-center rounded-2xl bg-accent-soft text-accent-2">
          <Loader2 v-if="reading" class="h-6 w-6 animate-spin" />
          <ImageUp v-else class="h-6 w-6" />
        </span>
        <span class="text-[15px] font-medium text-zinc-50">
          {{ reading ? t("totp.reading") : t("totp.dropScreenshot") }}
        </span>
        <span class="max-w-xs text-sm leading-relaxed text-zinc-400">
          {{ t("totp.orPaste", { shortcut: isMac ? "⌘V" : "Ctrl+V" }) }}
        </span>
      </button>
      <input ref="fileInput" type="file" accept="image/*" class="hidden" @change="onFile" />
      <button type="button" class="btn btn-ghost w-full" @click="mode = 'key'; error = ''">
        <KeyRound class="h-4 w-4" /> {{ t("totp.enterKeyInstead") }}
      </button>
    </template>

    <template v-else-if="!scanned">
      <div>
        <label class="field-label" for="totp-name">{{ t("editor.name") }}</label>
        <input id="totp-name" v-model="name" data-autofocus class="field" :placeholder="defaultName || t('totp.namePlaceholder')" autocomplete="off" dir="auto" />
      </div>
      <div>
        <label class="field-label" for="totp-key">{{ t("totp.key") }}</label>
        <input id="totp-key" v-model="key" class="field field-mono" :placeholder="t('totp.keyPlaceholder')" autocomplete="off" autocapitalize="off" spellcheck="false" dir="ltr" />
        <p v-if="keyProblem" class="mt-1.5 text-xs text-amber2">{{ keyProblem }}</p>
        <p v-else class="field-hint">{{ t("totp.keyHint") }}</p>
      </div>
      <Disclosure v-model="advanced" :label="t('totp.advanced')">
        <div class="grid grid-cols-3 gap-2">
          <label>
            <span class="field-label">{{ t("totp.digits") }}</span>
            <select v-model.number="digits" class="field select">
              <option :value="6">6</option>
              <option :value="7">7</option>
              <option :value="8">8</option>
            </select>
          </label>
          <label>
            <span class="field-label">{{ t("totp.seconds") }}</span>
            <input v-model.number="period" class="field" type="number" min="15" max="120" dir="ltr" />
          </label>
          <label>
            <span class="field-label">{{ t("totp.algorithm") }}</span>
            <select v-model="algorithm" class="field select">
              <option value="SHA1">SHA-1</option>
              <option value="SHA256">SHA-256</option>
              <option value="SHA512">SHA-512</option>
            </select>
          </label>
        </div>
      </Disclosure>
      <button type="button" class="btn btn-ghost w-full" @click="mode = 'scan'; reset()">
        <ImageUp class="h-4 w-4" /> {{ t("totp.useQrInstead") }}
      </button>
    </template>

    <p v-if="error" class="alert-error" role="alert">{{ error }}</p>

    <template v-if="draft">
      <div v-if="scanned">
        <label class="field-label" for="totp-found-name">{{ t("editor.name") }}</label>
        <input id="totp-found-name" v-model="name" class="field" autocomplete="off" dir="auto" />
      </div>
      <div class="anim-pop flex items-center gap-3.5 rounded-2xl bg-panel-2 p-4 shadow-surface" data-testid="totp-preview">
        <ItemAvatar :title="draft.name || '?'" kind="totp" />
        <div class="min-w-0 flex-1">
          <p class="truncate text-sm text-zinc-400" :dir="draft.config.account ? 'ltr' : 'auto'">{{ draft.config.account || draft.name || t("totp.yourCode") }}</p>
          <p class="totp-digit font-mono text-2xl font-semibold text-zinc-50" dir="ltr">{{ preview ? formatCode(preview.code) : "••• •••" }}</p>
        </div>
        <CountdownRing v-if="preview" :remaining="preview.remainingSecs" :period="preview.period" />
      </div>
      <button type="button" class="btn btn-primary btn-lg w-full" :disabled="busy" @click="submit">
        {{ busy ? t("common.saving") : submitText }}
      </button>
      <button v-if="scanned" type="button" class="btn btn-ghost w-full" @click="reset">{{ t("totp.scanDifferent") }}</button>
    </template>
  </div>
</template>
