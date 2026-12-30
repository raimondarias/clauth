<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import { ShieldCheck, Copy, Plus, Pencil, Trash2, SearchX, QrCode } from "lucide-vue-next";
import { useVaultStore } from "@/stores/vault";
import { useUiStore } from "@/stores/ui";
import { copyText } from "@/lib/clipboard";
import { toast } from "@/lib/toast";
import type { VaultItem } from "@/lib/types";

const vault = useVaultStore();
const ui = useUiStore();

const codes = ref<Record<string, { code: string; remainingSecs: number; period: number }>>({});
let timer: ReturnType<typeof setInterval> | null = null;

const totpItems = computed(() =>
  vault.items.filter((i) => !i.deletedAt && (i.kind === "totp" || i.hasTotp)),
);

const filtered = computed(() => {
  const q = ui.query.trim().toLowerCase();
  if (!q) return totpItems.value;
  return totpItems.value.filter((i) =>
    [i.title, i.totp?.issuer ?? "", i.totp?.account ?? "", i.username ?? ""]
      .join(" ")
      .toLowerCase()
      .includes(q),
  );
});

async function refreshAll() {
  const next: typeof codes.value = {};
  for (const item of totpItems.value) {
    try {
      next[item.id] = await vault.totpNow(item.id);
    } catch {
      /* skip broken entries; surfaced by missing code */
    }
  }
  codes.value = next;
}

onMounted(() => {
  void refreshAll();
  timer = setInterval(() => void refreshAll(), 1000);
});
onBeforeUnmount(() => {
  if (timer) clearInterval(timer);
});

function displayName(item: VaultItem): string {
  return item.totp?.issuer?.trim() || item.title;
}

function subtitle(item: VaultItem): string {
  return item.totp?.account?.trim() || item.username || item.title;
}

function formatCode(code: string): string {
  if (code.length === 6) return `${code.slice(0, 3)} ${code.slice(3)}`;
  if (code.length === 8) return `${code.slice(0, 4)} ${code.slice(4)}`;
  return code;
}

function progress(item: VaultItem): number {
  const c = codes.value[item.id];
  if (!c || c.period === 0) return 0;
  return ((c.period - c.remainingSecs) / c.period) * 100;
}

async function onCopy(item: VaultItem) {
  const code = codes.value[item.id]?.code;
  if (code) await copyText(code, "One-time code copied");
  else toast("Code not ready yet", "error");
}
</script>

<template>
  <div class="flex h-full flex-col overflow-y-auto">
    <div class="mx-auto w-full max-w-5xl px-4 py-5 sm:px-6 sm:py-6">
      <div class="flex flex-wrap items-start justify-between gap-3">
        <div>
          <h1 class="flex items-center gap-2 text-xl font-semibold tracking-tight text-zinc-50">
            <ShieldCheck class="h-5.5 w-5.5 text-mint" /> Authenticator
          </h1>
          <p class="mt-1 max-w-xl text-sm text-zinc-500">
            One-time codes (TOTP) generated locally from secrets stored inside your encrypted vault. They refresh every 30 seconds.
          </p>
        </div>
        <button
          class="flex items-center gap-1.5 rounded-lg bg-accent px-3.5 py-2 text-sm font-medium text-white shadow hover:bg-accent-2"
          @click="ui.openEditor({ item: null, kind: 'totp' })"
        >
          <Plus class="h-4 w-4" /> Add code
        </button>
      </div>

      <div v-if="filtered.length === 0" class="mt-10 flex flex-col items-center gap-3 rounded-2xl border border-dashed border-line-2 px-6 py-14 text-center">
        <SearchX v-if="ui.query" class="h-8 w-8 text-zinc-600" />
        <QrCode v-else class="h-8 w-8 text-zinc-600" />
        <p class="text-sm text-zinc-400">
          {{ ui.query ? `No codes match “${ui.query}”.` : "No authenticator codes yet." }}
        </p>
        <p v-if="!ui.query" class="max-w-md text-xs leading-relaxed text-zinc-600">
          When a site offers two-factor setup, choose “Enter a setup key” (or scan its QR code with your phone) and paste the
          <code class="rounded bg-panel-3 px-1 py-0.5 font-mono text-zinc-300">otpauth://</code> link or base32 secret here. Logins can also carry their own 2FA code.
        </p>
        <button
          v-if="!ui.query"
          class="mt-1 flex items-center gap-1.5 rounded-lg bg-accent px-3.5 py-2 text-sm font-medium text-white hover:bg-accent-2"
          @click="ui.openEditor({ item: null, kind: 'totp' })"
        >
          <Plus class="h-4 w-4" /> Add your first code
        </button>
      </div>

      <div v-else class="mt-5 grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-3">
        <article
          v-for="item in filtered"
          :key="item.id"
          class="group relative overflow-hidden rounded-2xl border border-line bg-panel p-4 transition hover:border-line-2"
        >
          <div class="flex items-start gap-3">
            <span class="flex h-11 w-11 shrink-0 items-center justify-center rounded-xl bg-mint/10 text-sm font-semibold text-mint">
              {{ displayName(item).slice(0, 1).toUpperCase() }}
            </span>
            <div class="min-w-0 flex-1">
              <h2 class="truncate text-sm font-semibold text-zinc-100">{{ displayName(item) }}</h2>
              <p class="truncate text-xs text-zinc-500">{{ subtitle(item) }}</p>
              <p v-if="item.kind !== 'totp'" class="truncate text-[11px] text-zinc-600">Linked to login “{{ item.title }}”</p>
            </div>
            <div class="flex shrink-0 gap-0.5 opacity-0 transition group-hover:opacity-100">
              <button class="rounded-md p-1.5 text-zinc-500 hover:bg-panel-3 hover:text-zinc-200" title="Edit" @click="ui.openEditor({ item })"><Pencil class="h-3.5 w-3.5" /></button>
              <button class="rounded-md p-1.5 text-zinc-500 hover:bg-panel-3 hover:text-rose2" title="Move to trash" @click="vault.trashItem(item.id)"><Trash2 class="h-3.5 w-3.5" /></button>
            </div>
          </div>

          <button class="mt-4 w-full rounded-xl bg-panel-2 px-4 py-3 text-left transition hover:bg-panel-3" title="Copy code" @click="onCopy(item)">
            <span v-if="codes[item.id]" class="totp-digit font-mono text-[26px] leading-none font-semibold tracking-[0.12em] text-zinc-50">
              {{ formatCode(codes[item.id].code) }}
            </span>
            <span v-else class="font-mono text-lg text-zinc-600">••••••</span>
            <span class="mt-2 flex items-center justify-between text-[11px] text-zinc-500">
              <span v-if="codes[item.id]">Refreshes in {{ codes[item.id].remainingSecs }}s</span>
              <span v-else>Computing…</span>
              <span class="flex items-center gap-1"><Copy class="h-3 w-3" /> Copy</span>
            </span>
            <span class="mt-2 block h-1 overflow-hidden rounded-full bg-line">
              <span class="block h-full rounded-full bg-mint transition-[width] duration-1000 ease-linear" :style="{ width: `${progress(item)}%` }" />
            </span>
          </button>
        </article>
      </div>
    </div>
  </div>
</template>
