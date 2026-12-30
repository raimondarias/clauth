<script setup lang="ts">
import { ref } from "vue";
import { X, FileUp, ShieldCheck, FileText, KeyRound, Loader2 } from "lucide-vue-next";
import PasswordField from "./PasswordField.vue";
import { useVaultStore } from "@/stores/vault";
import { toast } from "@/lib/toast";

const emit = defineEmits<{ close: []; imported: [] }>();
const vault = useVaultStore();

const tab = ref<"file" | "totp">("file");
const passphrase = ref("");
const totpText = ref("");
const busy = ref(false);
const result = ref<{ added: number; skipped: number; warnings: string[] } | null>(null);

async function runFile() {
  busy.value = true;
  result.value = null;
  try {
    result.value = await vault.importFromFile(passphrase.value || undefined);
    if (result.value.added > 0) emit("imported");
  } catch (e) {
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
    if (result.value.added > 0) emit("imported");
  } catch (e) {
    toast(vault.errMessage(e), "error");
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <Transition name="modal">
    <div class="fixed inset-0 z-50 flex items-end justify-center bg-black/60 backdrop-blur-sm sm:items-center sm:p-4" @click.self="emit('close')">
      <div class="modal-card flex max-h-[94dvh] w-full max-w-xl flex-col overflow-hidden rounded-t-2xl border border-line-2 bg-panel shadow-pop sm:rounded-2xl">
        <div class="flex items-center justify-between border-b border-line px-5 py-4">
          <h2 class="flex items-center gap-2 text-base font-semibold text-zinc-50">
            <FileUp class="h-5 w-5 text-accent-2" /> Import
          </h2>
          <button class="icon-btn" aria-label="Close" @click="emit('close')"><X class="h-5 w-5" /></button>
        </div>

        <div class="segmented mx-5 mt-4 grid-cols-2" role="tablist" aria-label="Import type">
          <button class="segment" :class="{ 'segment-active': tab === 'file' }" role="tab" :aria-selected="tab === 'file'" @click="tab = 'file'">
            Passwords file
          </button>
          <button class="segment" :class="{ 'segment-active': tab === 'totp' }" role="tab" :aria-selected="tab === 'totp'" @click="tab = 'totp'">
            2FA codes
          </button>
        </div>

        <div class="flex-1 space-y-4 overflow-y-auto px-5 py-4">
          <template v-if="tab === 'file'">
            <p class="text-sm text-zinc-400">
              Proton Pass ZIP or CSV, plus Chrome, Bitwarden, 1Password and KeePass CSV. Parsed on this device, saved encrypted.
            </p>
            <PasswordField
              v-model="passphrase"
              label="Proton export passphrase"
              placeholder="Only for encrypted ZIP"
              autocomplete="off"
              hint="Leave empty for CSV and plain ZIP files."
            />
            <button class="btn btn-primary w-full" :disabled="busy" @click="runFile">
              <Loader2 v-if="busy" class="h-4 w-4 animate-spin" />
              <FileUp v-else class="h-4 w-4" />
              Choose file…
            </button>
            <p class="flex items-start gap-2 text-xs text-zinc-500">
              <ShieldCheck class="mt-0.5 h-3.5 w-3.5 shrink-0 text-mint" />
              Delete the source file after importing. CSV files are unencrypted.
            </p>
          </template>

          <template v-else>
            <p class="text-sm text-zinc-400">
              Paste one code per line. Google Authenticator export QR, <code class="rounded bg-panel-3 px-1 font-mono text-xs text-zinc-300">otpauth://</code> links, or base32 secrets.
            </p>
            <div>
              <label class="field-label" for="totp-import">Codes</label>
              <textarea
                id="totp-import"
                v-model="totpText"
                rows="6"
                class="field field-mono text-xs"
                placeholder="otpauth-migration://offline?data=…"
                spellcheck="false"
                autocomplete="off"
              />
              <p class="field-hint">Google Authenticator: Transfer accounts → Export. Scan each QR, paste its text here.</p>
            </div>
            <button class="btn btn-primary w-full" :disabled="busy || !totpText.trim()" @click="runTotp">
              <Loader2 v-if="busy" class="h-4 w-4 animate-spin" />
              <KeyRound v-else class="h-4 w-4" />
              Import codes
            </button>
          </template>

          <div v-if="result" class="rounded-xl border border-line bg-panel-2 px-4 py-3 text-sm">
            <p class="flex items-center gap-2 font-medium text-zinc-100">
              <FileText class="h-4 w-4 text-mint" />
              Added {{ result.added }} item{{ result.added === 1 ? "" : "s" }}
              <span v-if="result.skipped" class="font-normal text-zinc-500">· {{ result.skipped }} skipped</span>
            </p>
            <ul v-if="result.warnings.length" class="mt-2 space-y-1 text-xs text-amber2">
              <li v-for="(w, i) in result.warnings.slice(0, 6)" :key="i">{{ w }}</li>
              <li v-if="result.warnings.length > 6">…and {{ result.warnings.length - 6 }} more</li>
            </ul>
          </div>
        </div>

        <div class="flex items-center justify-end border-t border-line px-5 py-4">
          <button class="btn btn-secondary" @click="emit('close')">Done</button>
        </div>
      </div>
    </div>
  </Transition>
</template>
