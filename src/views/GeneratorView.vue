<script setup lang="ts">
import { computed, ref } from "vue";
import { Copy, Eye, EyeOff, RefreshCw, Plus, History } from "lucide-vue-next";
import StrengthMeter from "@/components/StrengthMeter.vue";
import Switch from "@/components/Switch.vue";
import { useVaultStore } from "@/stores/vault";
import { useUiStore } from "@/stores/ui";
import { copyText } from "@/lib/clipboard";
import type { PasswordOptions } from "@/lib/types";

const vault = useVaultStore();
const ui = useUiStore();

const tab = ref<"password" | "passphrase">("password");
const result = ref("");
// Kept in memory only, and gone when leaving this screen. Hidden by default
// so that old passwords are not left readable over someone's shoulder.
const history = ref<string[]>([]);
const shownEntry = ref<string | null>(null);

function clearHistory() {
  history.value = [];
  shownEntry.value = null;
}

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
  shownEntry.value = null;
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

const labelCls = "text-sm text-zinc-200";
const hintCls = "text-xs text-zinc-500";
</script>

<template>
  <div class="flex h-full flex-col overflow-y-auto">
    <div class="mx-auto w-full max-w-2xl px-4 pt-2 pb-10 sm:px-6">
      <h1 class="page-title">Generator</h1>

      <div class="segmented mt-5 grid-cols-2" role="tablist" aria-label="Generator type">
        <button
          class="segment"
          :class="{ 'segment-active': tab === 'password' }"
          role="tab"
          :aria-selected="tab === 'password'"
          @click="switchTab('password')"
        >
          Password
        </button>
        <button
          class="segment"
          :class="{ 'segment-active': tab === 'passphrase' }"
          role="tab"
          :aria-selected="tab === 'passphrase'"
          @click="switchTab('passphrase')"
        >
          Passphrase
        </button>
      </div>

      <!-- Result -->
      <div class="mt-4 panel p-5">
        <p v-if="result" class="font-mono text-base leading-relaxed break-all text-zinc-50 sm:text-lg">{{ result }}</p>
        <p v-else class="text-sm text-zinc-600">Press Generate.</p>
        <StrengthMeter v-if="tab === 'password' && result" class="mt-4" :password="result" />
        <div class="mt-4 flex flex-wrap gap-2">
          <button class="btn btn-primary" @click="generate">
            <RefreshCw class="h-4 w-4" /> Generate
          </button>
          <button
            class="btn btn-secondary"
            :disabled="!result"
            @click="result && copyText(result, 'Copied')"
          >
            <Copy class="h-4 w-4" /> Copy
          </button>
          <button
            v-if="tab === 'password'"
            class="btn btn-secondary"
            :disabled="!result"
            @click="saveAsLogin"
          >
            <Plus class="h-4 w-4" /> Save it
          </button>
        </div>
      </div>

      <!-- Password options -->
      <div v-if="tab === 'password'" class="mt-4 space-y-4 panel p-5">
        <div>
          <div class="mb-2 flex items-center justify-between">
            <label for="pw-length" class="text-sm text-zinc-200">Length</label>
            <span class="rounded-md bg-panel-3 px-2 py-0.5 font-mono text-sm text-zinc-100">{{ opts.length }}</span>
          </div>
          <input id="pw-length" v-model.number="opts.length" type="range" min="8" max="64" class="w-full accent-[#6e6bf2]" @change="generate" />
          <p :class="hintCls">20+ recommended.</p>
        </div>

        <div class="space-y-3">
          <label v-for="row in [
            { key: 'includeUppercase' as const, label: 'Uppercase letters', hint: 'A–Z' },
            { key: 'includeLowercase' as const, label: 'Lowercase letters', hint: 'a–z' },
            { key: 'includeDigits' as const, label: 'Numbers', hint: '0–9' },
            { key: 'includeSymbols' as const, label: 'Symbols', hint: '! @ # $ % …' },
            { key: 'excludeAmbiguous' as const, label: 'Exclude ambiguous', hint: 'No 0 O 1 l I' },
          ]" :key="row.key" class="flex cursor-pointer items-center gap-3">
            <Switch v-model="opts[row.key]" :label="row.label" @click.prevent="generate()" />
            <span class="flex-1">
              <span :class="labelCls">{{ row.label }}</span>
              <span class="block" :class="hintCls">{{ row.hint }}</span>
            </span>
          </label>
        </div>
        <p v-if="!anyClass" class="text-xs text-amber2">Pick at least one type.</p>
      </div>

      <!-- Passphrase options -->
      <div v-else class="mt-4 space-y-4 panel p-5">
        <div>
          <div class="mb-2 flex items-center justify-between">
            <label for="pp-words" class="text-sm text-zinc-200">Words</label>
            <span class="rounded-md bg-panel-3 px-2 py-0.5 font-mono text-sm text-zinc-100">{{ words }}</span>
          </div>
          <input id="pp-words" v-model.number="words" type="range" min="3" max="10" class="w-full accent-[#6e6bf2]" @change="generate" />
          <p :class="hintCls">5–6 words. Easy and strong.</p>
        </div>
        <div>
          <label class="mb-1.5 block text-sm text-zinc-200" for="pp-sep">Separator</label>
          <div class="flex gap-2">
            <button
              v-for="s in ['-', '_', '.', ' ']"
              :key="s"
              class="rounded-lg border px-3.5 py-2 font-mono text-sm transition-all duration-150 active:scale-95"
              :class="separator === s ? 'border-accent bg-accent-soft text-white' : 'border-line-2 text-zinc-400 hover:border-line hover:text-zinc-100'"
              @click="separator = s; generate()"
            >
              {{ s === " " ? "space" : s }}
            </button>
          </div>
        </div>
      </div>

      <div v-if="history.length > 1" class="mt-4 panel p-4">
        <div class="mb-2 flex items-center justify-between gap-2">
          <p class="flex items-center gap-1.5 text-xs font-medium tracking-wide text-zinc-500 uppercase">
            <History class="h-3.5 w-3.5" /> Recent
          </p>
          <button class="btn btn-ghost btn-sm" @click="clearHistory">Clear</button>
        </div>
        <ul class="space-y-1">
          <li v-for="(h, i) in history" :key="h" class="flex items-center gap-2">
            <span class="min-w-0 flex-1 truncate font-mono text-sm text-zinc-300">
              {{ shownEntry === h ? h : "••••••••••••" }}
            </span>
            <button
              class="icon-btn"
              :title="shownEntry === h ? 'Hide' : 'Show'"
              :aria-label="`${shownEntry === h ? 'Hide' : 'Show'} recent password ${i + 1}`"
              @click="shownEntry = shownEntry === h ? null : h"
            >
              <EyeOff v-if="shownEntry === h" class="h-3.5 w-3.5" />
              <Eye v-else class="h-3.5 w-3.5" />
            </button>
            <button class="icon-btn" title="Copy" :aria-label="`Copy recent password ${i + 1}`" @click="copyText(h, 'Copied')">
              <Copy class="h-3.5 w-3.5" />
            </button>
          </li>
        </ul>
      </div>
    </div>
  </div>
</template>
