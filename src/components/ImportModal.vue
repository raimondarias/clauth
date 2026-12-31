<script setup lang="ts">
import { computed, ref } from "vue";
import { ChevronRight, FileSpreadsheet, FileUp, ShieldCheck, FileText, Loader2, Mail, TriangleAlert } from "lucide-vue-next";
import Modal from "./Modal.vue";
import PasswordField from "./PasswordField.vue";
import { useVaultStore } from "@/stores/vault";
import { useUiStore } from "@/stores/ui";
import { toast } from "@/lib/toast";

const emit = defineEmits<{ close: [] }>();
const vault = useVaultStore();
const ui = useUiStore();

const sources = [
  { id: "proton" as const, label: "Proton Pass", desc: "A ZIP or CSV export", icon: Mail },
  { id: "csv" as const, label: "Another password app", desc: "Chrome, Bitwarden, 1Password, KeePass", icon: FileSpreadsheet },
  { id: "totp" as const, label: "2FA codes", desc: "Google Authenticator and others", icon: ShieldCheck },
];

const source = ref<"proton" | "csv" | "totp" | null>(null);
const passphrase = ref("");
const totpText = ref("");
const busy = ref(false);
const result = ref<{ added: number; skipped: number; warnings: string[] } | null>(null);
const fromFile = ref(false);

const title = computed(() => sources.find((s) => s.id === source.value)?.label ?? "Import from another app");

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
        <p class="text-sm text-zinc-400">Where are your passwords now?</p>
        <button
          v-for="s in sources"
          :key="s.id"
          type="button"
          class="lift flex w-full items-center gap-4 rounded-2xl bg-panel-2 p-4 text-left shadow-surface hover:bg-panel-3"
          @click="choose(s.id)"
        >
          <span class="flex h-11 w-11 shrink-0 items-center justify-center rounded-xl bg-accent-soft text-accent-2">
            <component :is="s.icon" class="h-5 w-5" />
          </span>
          <span class="min-w-0 flex-1">
            <span class="block text-[15px] font-semibold text-zinc-50">{{ s.label }}</span>
            <span class="block text-[13px] text-zinc-400">{{ s.desc }}</span>
          </span>
          <ChevronRight class="h-5 w-5 shrink-0 text-zinc-600" />
        </button>
      </template>

      <template v-else-if="source !== 'totp'">
        <p class="text-sm leading-relaxed text-zinc-400">
          {{
            source === "proton"
              ? "In Proton Pass, open Settings, then Export. Choose the file it saves."
              : "In your old app, export your passwords as a CSV file. Then choose that file here."
          }}
        </p>
        <PasswordField
          v-if="source === 'proton'"
          v-model="passphrase"
          label="Export passphrase"
          placeholder="Only if you set one"
          autocomplete="off"
        />
        <button class="btn btn-primary btn-lg w-full" :disabled="busy" @click="runFile">
          <Loader2 v-if="busy" class="h-4 w-4 animate-spin" />
          <FileUp v-else class="h-4 w-4" />
          {{ busy ? "Importing…" : "Choose file" }}
        </button>
        <p class="text-xs text-zinc-500">The file is read on this device. Delete it afterwards, anyone can open a CSV.</p>
      </template>

      <template v-else>
        <p class="text-sm leading-relaxed text-zinc-400">
          In Google Authenticator, open the menu, then Transfer accounts, then Export. Take a screenshot of the QR code.
        </p>
        <button type="button" class="btn btn-primary btn-lg w-full" :disabled="busy" @click="scanInstead">Add the QR screenshot</button>
        <div>
          <label class="field-label" for="totp-import">Or paste the codes as text, one per line</label>
          <textarea
            id="totp-import"
            v-model="totpText"
            rows="4"
            class="field field-mono text-xs"
            placeholder="otpauth://…"
            spellcheck="false"
            autocomplete="off"
          />
        </div>
        <button class="btn btn-secondary w-full" :disabled="busy || !totpText.trim()" @click="runTotp">
          <Loader2 v-if="busy" class="h-4 w-4 animate-spin" />
          {{ busy ? "Importing…" : "Import codes" }}
        </button>
      </template>

      <div v-if="result" class="rounded-xl bg-panel-2 px-4 py-3 text-sm break-words shadow-surface" role="status">
        <p class="flex items-center gap-2 font-medium text-zinc-100">
          <FileText class="h-4 w-4 text-mint" />
          Added {{ result.added }} item{{ result.added === 1 ? "" : "s" }}
          <span v-if="result.skipped" class="font-normal text-zinc-500">· {{ result.skipped }} skipped</span>
        </p>
        <ul v-if="result.warnings.length" class="mt-2 max-h-40 space-y-1 overflow-y-auto text-xs text-amber2">
          <li v-for="(w, i) in result.warnings" :key="i">{{ w }}</li>
        </ul>
      </div>

      <p v-if="result && fromFile" class="flex items-start gap-2 rounded-xl bg-amber2/10 px-3.5 py-3 text-sm text-amber2">
        <TriangleAlert class="mt-0.5 h-4 w-4 shrink-0" />
        The source file is unencrypted unless you exported it with a passphrase. Delete it now.
      </p>

      <button v-if="result" class="btn btn-secondary w-full" :disabled="busy" @click="close">Done</button>
    </div>
  </Modal>
</template>
