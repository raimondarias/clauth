<script setup lang="ts">
import { ref } from "vue";
import { X, FileUp, ShieldCheck, FileText, KeyRound, Loader2, TriangleAlert } from "lucide-vue-next";
import PasswordField from "./PasswordField.vue";
import { useVaultStore } from "@/stores/vault";
import { toast } from "@/lib/toast";
import { useDialog } from "@/lib/useDialog";

const emit = defineEmits<{ close: [] }>();
const vault = useVaultStore();

const tab = ref<"file" | "totp">("file");
const passphrase = ref("");
const totpText = ref("");
const busy = ref(false);
const result = ref<{ added: number; skipped: number; warnings: string[] } | null>(null);
const fromFile = ref(false);
const dialog = ref<HTMLElement | null>(null);

function close() {
  if (!busy.value) emit("close");
}

useDialog(dialog, { onEscape: close });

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
  <Transition name="modal">
    <div class="fixed inset-0 z-50 flex items-end justify-center bg-black/60 backdrop-blur-sm sm:items-center sm:p-4" @click.self="close">
      <div
        ref="dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby="import-title"
        class="modal-card flex max-h-[94dvh] w-full max-w-xl flex-col overflow-hidden rounded-t-2xl border border-line-2 bg-panel shadow-pop sm:rounded-2xl">
        <div class="flex items-center justify-between border-b border-line px-5 py-4">
          <h2 id="import-title" class="flex items-center gap-2 text-base font-semibold text-zinc-50">
            <FileUp class="h-5 w-5 text-accent-2" /> Import
          </h2>
          <button class="icon-btn disabled:opacity-40" aria-label="Close" :disabled="busy" @click="close"><X class="h-5 w-5" /></button>
        </div>

        <div class="segmented mx-5 mt-4 grid-cols-2" role="tablist" aria-label="Import type">
          <button class="segment" :class="{ 'segment-active': tab === 'file' }" role="tab" :aria-selected="tab === 'file'" :disabled="busy" @click="tab = 'file'">
            Passwords file
          </button>
          <button class="segment" :class="{ 'segment-active': tab === 'totp' }" role="tab" :aria-selected="tab === 'totp'" :disabled="busy" @click="tab = 'totp'">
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
              {{ busy ? "Importing…" : "Choose file…" }}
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
              {{ busy ? "Importing…" : "Import codes" }}
            </button>
          </template>

          <div v-if="result" class="rounded-xl border border-line bg-panel-2 px-4 py-3 text-sm break-words" role="status">
            <p class="flex items-center gap-2 font-medium text-zinc-100">
              <FileText class="h-4 w-4 text-mint" />
              Added {{ result.added }} item{{ result.added === 1 ? "" : "s" }}
              <span v-if="result.skipped" class="font-normal text-zinc-500">· {{ result.skipped }} skipped</span>
            </p>
            <ul v-if="result.warnings.length" class="mt-2 max-h-40 space-y-1 overflow-y-auto text-xs text-amber2">
              <li v-for="(w, i) in result.warnings" :key="i">{{ w }}</li>
            </ul>
          </div>

          <p v-if="result && fromFile" class="flex items-start gap-2 rounded-lg border border-amber2/30 bg-amber2/10 px-3 py-2.5 text-sm text-amber2">
            <TriangleAlert class="mt-0.5 h-4 w-4 shrink-0" />
            The source file is unencrypted unless you exported it with a passphrase. Delete it now.
          </p>
        </div>

        <div class="flex items-center justify-end border-t border-line px-5 py-4">
          <button class="btn btn-secondary" :disabled="busy" @click="close">{{ result ? "Done" : "Close" }}</button>
        </div>
      </div>
    </div>
  </Transition>
</template>
