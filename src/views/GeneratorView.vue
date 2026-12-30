<script setup lang="ts">
import { computed, ref } from "vue";
import { KeyRound, Copy, RefreshCw, Plus, History } from "lucide-vue-next";
import StrengthMeter from "@/components/StrengthMeter.vue";
import { useVaultStore } from "@/stores/vault";
import { useUiStore } from "@/stores/ui";
import { copyText } from "@/lib/clipboard";
import type { PasswordOptions } from "@/lib/types";

const vault = useVaultStore();
const ui = useUiStore();

const tab = ref<"password" | "passphrase">("password");
const result = ref("");
const history = ref<string[]>([]);

const opts = ref<PasswordOptions>({
  length: 20,
  includeUppercase: true,
  includeLowercase: true,
  includeDigits: true,
  includeSymbols: true,
  excludeAmbiguous: false,
});
const words = ref(5);
const separator = ref("-");

const anyClass = computed(
  () => opts.value.includeUppercase || opts.value.includeLowercase || opts.value.includeDigits || opts.value.includeSymbols,
);

async function generate() {
  result.value =
    tab.value === "password"
      ? await vault.generatePassword({ ...opts.value })
      : await vault.generatePassphrase(words.value, separator.value);
  history.value = [result.value, ...history.value.filter((h) => h !== result.value)].slice(0, 8);
}

function switchTab(t: "password" | "passphrase") {
  tab.value = t;
  void generate();
}

function saveAsLogin() {
  if (!result.value) return;
  ui.openEditor({ item: null, kind: "login", prefillPassword: result.value, prefillTitle: "" });
}

const toggleCls =
  "relative h-6 w-11 shrink-0 rounded-full transition-colors";
const knobCls = "absolute top-0.5 h-5 w-5 rounded-full bg-white shadow transition-all";
const labelCls = "text-sm text-zinc-200";
const hintCls = "text-xs text-zinc-500";
</script>

<template>
  <div class="flex h-full flex-col overflow-y-auto">
    <div class="mx-auto w-full max-w-2xl px-4 py-5 sm:px-6 sm:py-6">
      <h1 class="flex items-center gap-2 text-xl font-semibold tracking-tight text-zinc-50">
        <KeyRound class="h-5.5 w-5.5 text-accent-2" /> Generator
      </h1>
      <p class="mt-1 text-sm text-zinc-500">Cryptographically secure passwords and passphrases, generated on this device.</p>

      <div class="mt-5 grid grid-cols-2 gap-1 rounded-xl border border-line bg-panel-2 p-1" role="tablist" aria-label="Generator type">
        <button
          class="rounded-lg px-3 py-2 text-sm font-medium transition"
          :class="tab === 'password' ? 'bg-accent text-white shadow' : 'text-zinc-400 hover:text-zinc-100'"
          role="tab"
          :aria-selected="tab === 'password'"
          @click="switchTab('password')"
        >
          Password
        </button>
        <button
          class="rounded-lg px-3 py-2 text-sm font-medium transition"
          :class="tab === 'passphrase' ? 'bg-accent text-white shadow' : 'text-zinc-400 hover:text-zinc-100'"
          role="tab"
          :aria-selected="tab === 'passphrase'"
          @click="switchTab('passphrase')"
        >
          Passphrase
        </button>
      </div>

      <!-- Result -->
      <div class="mt-4 rounded-2xl border border-line bg-panel p-4 sm:p-5">
        <p v-if="result" class="font-mono text-base leading-relaxed break-all text-zinc-50 sm:text-lg">{{ result }}</p>
        <p v-else class="text-sm text-zinc-600">Press “Generate” to create one.</p>
        <StrengthMeter v-if="tab === 'password' && result" class="mt-4" :password="result" />
        <div class="mt-4 flex flex-wrap gap-2">
          <button class="flex items-center gap-1.5 rounded-lg bg-accent px-3.5 py-2 text-sm font-medium text-white hover:bg-accent-2" @click="generate">
            <RefreshCw class="h-4 w-4" /> Generate
          </button>
          <button
            class="flex items-center gap-1.5 rounded-lg border border-line-2 px-3.5 py-2 text-sm text-zinc-200 hover:border-accent disabled:opacity-40"
            :disabled="!result"
            @click="result && copyText(result, 'Copied to clipboard')"
          >
            <Copy class="h-4 w-4" /> Copy
          </button>
          <button
            v-if="tab === 'password'"
            class="flex items-center gap-1.5 rounded-lg border border-line-2 px-3.5 py-2 text-sm text-zinc-200 hover:border-accent disabled:opacity-40"
            :disabled="!result"
            @click="saveAsLogin"
          >
            <Plus class="h-4 w-4" /> Save as login
          </button>
        </div>
      </div>

      <!-- Password options -->
      <div v-if="tab === 'password'" class="mt-4 space-y-4 rounded-2xl border border-line bg-panel p-4 sm:p-5">
        <div>
          <div class="mb-2 flex items-center justify-between">
            <label for="pw-length" class="text-sm text-zinc-200">Length</label>
            <span class="rounded-md bg-panel-3 px-2 py-0.5 font-mono text-sm text-zinc-100">{{ opts.length }}</span>
          </div>
          <input id="pw-length" v-model.number="opts.length" type="range" min="8" max="64" class="w-full accent-[#6e6bf2]" @change="generate" />
          <p :class="hintCls">Longer is stronger. 20+ characters is a good default.</p>
        </div>

        <div class="space-y-3">
          <label v-for="row in [
            { key: 'includeUppercase' as const, label: 'Uppercase letters', hint: 'A–Z' },
            { key: 'includeLowercase' as const, label: 'Lowercase letters', hint: 'a–z' },
            { key: 'includeDigits' as const, label: 'Numbers', hint: '0–9' },
            { key: 'includeSymbols' as const, label: 'Symbols', hint: '! @ # $ % …' },
            { key: 'excludeAmbiguous' as const, label: 'Exclude ambiguous characters', hint: 'No 0/O, 1/l/I — easier to type by hand' },
          ]" :key="row.key" class="flex cursor-pointer items-center gap-3">
            <button
              type="button"
              :class="`${toggleCls} ${opts[row.key] ? 'bg-accent' : 'bg-panel-3'}`"
              role="switch"
              :aria-checked="opts[row.key]"
              @click.prevent="opts[row.key] = !opts[row.key]; generate()"
            >
              <span :class="`${knobCls} ${opts[row.key] ? 'left-[22px]' : 'left-0.5'}`" />
            </button>
            <span class="flex-1">
              <span :class="labelCls">{{ row.label }}</span>
              <span class="block" :class="hintCls">{{ row.hint }}</span>
            </span>
          </label>
        </div>
        <p v-if="!anyClass" class="text-xs text-amber2">Select at least one character type — lowercase is used as a fallback.</p>
      </div>

      <!-- Passphrase options -->
      <div v-else class="mt-4 space-y-4 rounded-2xl border border-line bg-panel p-4 sm:p-5">
        <div>
          <div class="mb-2 flex items-center justify-between">
            <label for="pp-words" class="text-sm text-zinc-200">Words</label>
            <span class="rounded-md bg-panel-3 px-2 py-0.5 font-mono text-sm text-zinc-100">{{ words }}</span>
          </div>
          <input id="pp-words" v-model.number="words" type="range" min="3" max="10" class="w-full accent-[#6e6bf2]" @change="generate" />
          <p :class="hintCls">5–6 words is easy to memorize and still very strong.</p>
        </div>
        <div>
          <label class="mb-1.5 block text-sm text-zinc-200" for="pp-sep">Separator</label>
          <div class="flex gap-2">
            <button
              v-for="s in ['-', '_', '.', ' ']"
              :key="s"
              class="rounded-lg border px-3.5 py-2 font-mono text-sm"
              :class="separator === s ? 'border-accent bg-accent-soft text-white' : 'border-line-2 text-zinc-400 hover:text-zinc-100'"
              @click="separator = s; generate()"
            >
              {{ s === " " ? "space" : s }}
            </button>
          </div>
        </div>
      </div>

      <div v-if="history.length > 1" class="mt-4 rounded-2xl border border-line bg-panel p-4">
        <p class="mb-2 flex items-center gap-1.5 text-xs font-medium tracking-wide text-zinc-500 uppercase"><History class="h-3.5 w-3.5" /> Recently generated (this session only)</p>
        <ul class="space-y-1">
          <li v-for="h in history" :key="h" class="flex items-center gap-2">
            <button class="min-w-0 flex-1 truncate text-left font-mono text-sm text-zinc-300 hover:text-white" :title="h" @click="copyText(h, 'Copied to clipboard')">{{ h }}</button>
            <button class="rounded p-1 text-zinc-500 hover:text-zinc-200" title="Copy" @click="copyText(h, 'Copied to clipboard')"><Copy class="h-3.5 w-3.5" /></button>
          </li>
        </ul>
      </div>
    </div>
  </div>
</template>
