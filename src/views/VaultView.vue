<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import {
  KeyRound,
  FileText,
  CreditCard,
  ShieldCheck,
  Star,
  Copy,
  Eye,
  EyeOff,
  Pencil,
  Trash2,
  RotateCcw,
  XCircle,
  ExternalLink,
  SearchX,
  ChevronLeft,
  Plus,
  Clock,
} from "lucide-vue-next";
import { useVaultStore } from "@/stores/vault";
import { useUiStore } from "@/stores/ui";
import { copyText } from "@/lib/clipboard";
import { toast } from "@/lib/toast";
import type { ItemKind, VaultItem } from "@/lib/types";

const vault = useVaultStore();
const ui = useUiStore();

const selectedId = ref<string | null>(null);
const revealed = ref<Record<string, string>>({});
const revealedPassword = ref(false);
const totpDisplay = ref<{ code: string; remainingSecs: number; period: number } | null>(null);
const confirmPurgeId = ref<string | null>(null);
let tickTimer: ReturnType<typeof setInterval> | null = null;

const inTrash = computed(() => ui.filter === "trash");

const filtered = computed(() => {
  let list = vault.items;
  if (ui.filter === "trash") list = list.filter((i) => i.deletedAt);
  else if (ui.filter === "favorites") list = list.filter((i) => i.favorite && !i.deletedAt);
  else if (ui.filter.startsWith("folder:")) {
    const f = ui.filter.slice("folder:".length);
    list = list.filter((i) => i.folder === f && !i.deletedAt);
  } else if (ui.filter.startsWith("tag:")) {
    const t = ui.filter.slice("tag:".length);
    list = list.filter((i) => i.tags.includes(t) && !i.deletedAt);
  } else {
    list = list.filter((i) => !i.deletedAt);
  }
  const q = ui.query.trim().toLowerCase();
  if (q) {
    list = list.filter((i) =>
      [i.title, i.username ?? "", i.url ?? "", i.folder ?? "", i.tags.join(" "), i.totp?.issuer ?? "", i.totp?.account ?? ""]
        .join(" ")
        .toLowerCase()
        .includes(q),
    );
  }
  // Favorites first, then alphabetical.
  return [...list].sort((a, b) => Number(b.favorite) - Number(a.favorite) || a.title.localeCompare(b.title));
});

const selected = computed<VaultItem | null>(
  () => filtered.value.find((i) => i.id === selectedId.value) ?? filtered.value[0] ?? null,
);

watch(filtered, (list) => {
  if (!list.some((i) => i.id === selectedId.value)) {
    selectedId.value = list[0]?.id ?? null;
    revealedPassword.value = false;
  }
});

watch(
  () => ui.filter,
  () => {
    selectedId.value = null;
    confirmPurgeId.value = null;
  },
);

const kindMeta: Record<ItemKind, { label: string; bg: string; text: string }> = {
  login: { label: "Login", bg: "bg-accent-soft", text: "text-accent-2" },
  totp: { label: "2FA", bg: "bg-mint/10", text: "text-mint" },
  card: { label: "Card", bg: "bg-amber2/10", text: "text-amber2" },
  note: { label: "Note", bg: "bg-zinc-500/15", text: "text-zinc-400" },
};

function kindIcon(kind: ItemKind) {
  return kind === "login" ? KeyRound : kind === "card" ? CreditCard : kind === "totp" ? ShieldCheck : FileText;
}

function subtitle(item: VaultItem): string {
  if (item.kind === "card") return item.cardNumber ? `•••• ${item.cardNumber.slice(-4)}` : "Payment card";
  if (item.totp?.issuer || item.totp?.account) return item.totp.account || item.totp.issuer;
  return item.username ?? item.url ?? kindMeta[item.kind].label;
}

function formatDate(unix: number): string {
  return new Date(unix * 1000).toLocaleDateString(undefined, { year: "numeric", month: "short", day: "numeric" });
}

async function refreshTotp() {
  const item = selected.value;
  if (!item?.hasTotp && item?.kind !== "totp") {
    totpDisplay.value = null;
    return;
  }
  try {
    totpDisplay.value = await vault.totpNow(item.id);
  } catch {
    totpDisplay.value = null;
  }
}

onMounted(() => {
  void refreshTotp();
  tickTimer = setInterval(() => void refreshTotp(), 1000);
});
onBeforeUnmount(() => {
  if (tickTimer) clearInterval(tickTimer);
});

watch(selected, () => {
  revealedPassword.value = false;
  confirmPurgeId.value = null;
  void refreshTotp();
});

async function toggleRevealPassword() {
  const item = selected.value;
  if (!item) return;
  if (revealedPassword.value) {
    revealedPassword.value = false;
    return;
  }
  if (!revealed.value[item.id]) {
    try {
      const r = await vault.reveal(item.id);
      revealed.value = {
        ...revealed.value,
        [item.id]: r.password ?? "",
        [`card:${item.id}`]: r.cardNumber ?? "",
        [`cvc:${item.id}`]: r.cardCvc ?? "",
      };
    } catch (e) {
      toast(vault.errMessage(e), "error");
      return;
    }
  }
  revealedPassword.value = true;
}

async function copySecret(item: VaultItem, field: "password" | "cardNumber" | "cardCvc" | "url" | "username") {
  if (field === "username" && item.username) return copyText(item.username, "Username copied");
  if (field === "url" && item.url) return copyText(item.url, "URL copied");
  if (field === "password") {
    if (!revealed.value[item.id]) {
      const r = await vault.reveal(item.id);
      revealed.value = { ...revealed.value, [item.id]: r.password ?? "" };
    }
    if (revealed.value[item.id]) return copyText(revealed.value[item.id], "Password copied");
    toast("No password stored", "error");
    return;
  }
  if (field === "cardNumber") {
    const r = await vault.reveal(item.id);
    if (r.cardNumber) return copyText(r.cardNumber, "Card number copied");
  }
  if (field === "cardCvc") {
    const r = await vault.reveal(item.id);
    if (r.cardCvc) return copyText(r.cardCvc, "CVC copied");
  }
}

function openUrl(url: string) {
  try {
    window.open(url, "_blank", "noopener,noreferrer");
  } catch {
    void copyText(url, "URL copied");
  }
}

async function onTrash(item: VaultItem) {
  await vault.trashItem(item.id);
}

async function onPurge(item: VaultItem) {
  if (confirmPurgeId.value !== item.id) {
    confirmPurgeId.value = item.id;
    return;
  }
  confirmPurgeId.value = null;
  await vault.purgeItem(item.id);
}

function formatTotp(code: string): string {
  return code.length === 6 ? `${code.slice(0, 3)} ${code.slice(3)}` : code;
}
</script>

<template>
  <div class="flex h-full min-h-0">
    <!-- List -->
    <section
      class="flex min-h-0 w-full shrink-0 flex-col border-r border-line bg-panel/40 md:w-[340px]"
      :class="selected && selectedId ? 'hidden md:flex' : 'flex'"
      aria-label="Vault items"
    >
      <div class="flex items-center justify-between border-b border-line px-4 py-3">
        <h2 class="text-sm font-semibold text-zinc-100">
          {{ ui.filter === "trash" ? "Trash" : "All items" }}
          <span class="ml-1 font-normal text-zinc-500">{{ filtered.length }}</span>
        </h2>
        <button class="text-xs text-accent-2 hover:text-white sm:hidden" @click="ui.openEditor({ item: null, kind: 'login' })">+ New</button>
      </div>

      <div v-if="filtered.length === 0" class="flex flex-1 flex-col items-center justify-center gap-3 px-6 text-center">
        <SearchX v-if="ui.query" class="h-8 w-8 text-zinc-600" />
        <p class="text-sm text-zinc-400">
          {{ ui.query ? `No items match “${ui.query}”.` : inTrash ? "Trash is empty." : "This vault is empty." }}
        </p>
        <p v-if="!ui.query && !inTrash" class="text-xs text-zinc-600">Add your first login, card, note or 2FA code with “New item”.</p>
        <button
          v-if="!ui.query && !inTrash"
          class="mt-1 flex items-center gap-1.5 rounded-lg bg-accent px-3.5 py-2 text-sm font-medium text-white hover:bg-accent-2"
          @click="ui.openEditor({ item: null, kind: 'login' })"
        >
          <Plus class="h-4 w-4" /> Add an item
        </button>
      </div>

      <ul v-else class="min-h-0 flex-1 overflow-y-auto p-2">
        <li v-for="item in filtered" :key="item.id">
          <button
            class="flex w-full items-center gap-3 rounded-xl px-3 py-2.5 text-left transition"
            :class="selected?.id === item.id ? 'bg-panel-3' : 'hover:bg-panel-2'"
            @click="selectedId = item.id"
          >
            <span class="flex h-10 w-10 shrink-0 items-center justify-center rounded-lg" :class="kindMeta[item.kind].bg">
              <component :is="kindIcon(item.kind)" class="h-5 w-5" :class="kindMeta[item.kind].text" />
            </span>
            <span class="min-w-0 flex-1">
              <span class="flex items-center gap-1.5">
                <span class="truncate text-sm font-medium text-zinc-100">{{ item.title }}</span>
                <Star v-if="item.favorite" class="h-3.5 w-3.5 shrink-0 fill-amber2 text-amber2" />
              </span>
              <span class="block truncate text-xs text-zinc-500">{{ subtitle(item) }}</span>
            </span>
            <ShieldCheck v-if="item.hasTotp && item.kind !== 'totp'" class="h-3.5 w-3.5 shrink-0 text-mint" aria-label="Has 2FA" />
          </button>
        </li>
      </ul>
    </section>

    <!-- Detail -->
    <section class="min-h-0 min-w-0 flex-1 overflow-y-auto" :class="selectedId ? 'block' : 'hidden md:block'" aria-label="Item details">
      <div v-if="!selected" class="flex h-full flex-col items-center justify-center gap-2 px-6 text-center">
        <KeyRound class="h-10 w-10 text-zinc-700" />
        <p class="text-sm text-zinc-500">Select an item to see its details.</p>
      </div>

      <div v-else class="mx-auto max-w-2xl px-4 py-5 sm:px-6 sm:py-6">
        <button class="mb-3 flex items-center gap-1 text-sm text-zinc-400 hover:text-zinc-100 md:hidden" @click="selectedId = null">
          <ChevronLeft class="h-4 w-4" /> Back to list
        </button>

        <div class="flex items-start gap-3.5">
          <span class="flex h-12 w-12 shrink-0 items-center justify-center rounded-xl" :class="kindMeta[selected.kind].bg">
            <component :is="kindIcon(selected.kind)" class="h-6 w-6" :class="kindMeta[selected.kind].text" />
          </span>
          <div class="min-w-0 flex-1">
            <h2 class="truncate text-xl font-semibold tracking-tight text-zinc-50">{{ selected.title }}</h2>
            <p class="mt-0.5 truncate text-sm text-zinc-500">{{ subtitle(selected) }}</p>
          </div>
          <div class="flex shrink-0 items-center gap-1">
            <button class="rounded-lg p-2 text-zinc-400 hover:bg-panel-3 hover:text-zinc-100" :title="selected.favorite ? 'Remove from favorites' : 'Add to favorites'" @click="vault.toggleFavorite(selected.id)">
              <Star class="h-4.5 w-4.5" :class="selected.favorite ? 'fill-amber2 text-amber2' : ''" />
            </button>
            <button v-if="!selected.deletedAt" class="rounded-lg p-2 text-zinc-400 hover:bg-panel-3 hover:text-zinc-100" title="Edit item" @click="ui.openEditor({ item: selected })">
              <Pencil class="h-4.5 w-4.5" />
            </button>
          </div>
        </div>

        <div v-if="selected.deletedAt" class="mt-4 flex flex-wrap items-center gap-2 rounded-xl border border-amber2/30 bg-amber2/10 px-4 py-3 text-sm text-amber2">
          <Trash2 class="h-4 w-4" /> This item is in the trash.
          <button class="ml-auto flex items-center gap-1.5 rounded-lg border border-amber2/40 px-2.5 py-1.5 text-xs font-medium hover:bg-amber2/20" @click="vault.restoreItem(selected.id)">
            <RotateCcw class="h-3.5 w-3.5" /> Restore
          </button>
        </div>

        <!-- Fields -->
        <dl class="mt-6 divide-y divide-line overflow-hidden rounded-2xl border border-line bg-panel">
          <div v-if="selected.username" class="flex min-w-0 items-center gap-3 px-4 py-3.5">
            <dt class="w-24 shrink-0 text-xs font-medium tracking-wide text-zinc-500 uppercase">Username</dt>
            <dd class="min-w-0 flex-1 truncate text-sm text-zinc-100">{{ selected.username }}</dd>
            <button class="rounded-md p-1.5 text-zinc-500 hover:bg-panel-3 hover:text-zinc-200" title="Copy username" @click="copySecret(selected, 'username')"><Copy class="h-4 w-4" /></button>
          </div>

          <div v-if="selected.hasPassword && selected.kind === 'login'" class="flex min-w-0 items-center gap-3 px-4 py-3.5">
            <dt class="w-24 shrink-0 text-xs font-medium tracking-wide text-zinc-500 uppercase">Password</dt>
            <dd class="min-w-0 flex-1 truncate font-mono text-sm text-zinc-100">
              {{ revealedPassword && revealed[selected.id] ? revealed[selected.id] : "••••••••••••" }}
            </dd>
            <button class="rounded-md p-1.5 text-zinc-500 hover:bg-panel-3 hover:text-zinc-200" :title="revealedPassword ? 'Hide password' : 'Reveal password'" @click="toggleRevealPassword">
              <EyeOff v-if="revealedPassword" class="h-4 w-4" />
              <Eye v-else class="h-4 w-4" />
            </button>
            <button class="rounded-md p-1.5 text-zinc-500 hover:bg-panel-3 hover:text-zinc-200" title="Copy password" @click="copySecret(selected, 'password')"><Copy class="h-4 w-4" /></button>
          </div>

          <div v-if="selected.url" class="flex min-w-0 items-center gap-3 px-4 py-3.5">
            <dt class="w-24 shrink-0 text-xs font-medium tracking-wide text-zinc-500 uppercase">Website</dt>
            <dd class="min-w-0 flex-1 truncate text-sm text-accent-2">{{ selected.url }}</dd>
            <button class="rounded-md p-1.5 text-zinc-500 hover:bg-panel-3 hover:text-zinc-200" title="Open website" @click="openUrl(selected.url!)"><ExternalLink class="h-4 w-4" /></button>
            <button class="rounded-md p-1.5 text-zinc-500 hover:bg-panel-3 hover:text-zinc-200" title="Copy URL" @click="copySecret(selected, 'url')"><Copy class="h-4 w-4" /></button>
          </div>

          <template v-if="selected.kind === 'card'">
            <div v-if="selected.hasPassword" class="flex min-w-0 items-center gap-3 px-4 py-3.5">
              <dt class="w-24 shrink-0 text-xs font-medium tracking-wide text-zinc-500 uppercase">Number</dt>
              <dd class="min-w-0 flex-1 truncate font-mono text-sm text-zinc-100">•••• •••• •••• {{ (selected.cardExpiry ? '' : '') }}{{ revealed[`card:${selected.id}`] ? revealed[`card:${selected.id}`].slice(-4) : "••••" }}</dd>
              <button class="rounded-md p-1.5 text-zinc-500 hover:bg-panel-3 hover:text-zinc-200" title="Copy card number" @click="copySecret(selected, 'cardNumber')"><Copy class="h-4 w-4" /></button>
            </div>
            <div v-if="selected.cardExpiry" class="flex min-w-0 items-center gap-3 px-4 py-3.5">
              <dt class="w-24 shrink-0 text-xs font-medium tracking-wide text-zinc-500 uppercase">Expiry</dt>
              <dd class="flex-1 font-mono text-sm text-zinc-100">{{ selected.cardExpiry }}</dd>
            </div>
            <div v-if="selected.hasPassword" class="flex min-w-0 items-center gap-3 px-4 py-3.5">
              <dt class="w-24 shrink-0 text-xs font-medium tracking-wide text-zinc-500 uppercase">CVC</dt>
              <dd class="flex-1 font-mono text-sm text-zinc-100">•••</dd>
              <button class="rounded-md p-1.5 text-zinc-500 hover:bg-panel-3 hover:text-zinc-200" title="Copy CVC" @click="copySecret(selected, 'cardCvc')"><Copy class="h-4 w-4" /></button>
            </div>
          </template>

          <div v-if="selected.folder || selected.tags.length" class="flex min-w-0 items-center gap-3 px-4 py-3.5">
            <dt class="w-24 shrink-0 text-xs font-medium tracking-wide text-zinc-500 uppercase">Organized</dt>
            <dd class="flex flex-1 flex-wrap gap-1.5">
              <span v-if="selected.folder" class="rounded-md bg-panel-3 px-2 py-1 text-xs text-zinc-300">{{ selected.folder }}</span>
              <span v-for="t in selected.tags" :key="t" class="rounded-md bg-accent-soft px-2 py-1 text-xs text-accent-2">#{{ t }}</span>
            </dd>
          </div>
        </dl>

        <!-- Linked TOTP -->
        <div v-if="selected.hasTotp || selected.kind === 'totp'" class="mt-4 flex items-center gap-4 rounded-2xl border border-mint/25 bg-mint/[0.06] px-4 py-4">
          <ShieldCheck class="h-6 w-6 shrink-0 text-mint" />
          <div class="min-w-0 flex-1">
            <p class="text-xs font-medium tracking-wide text-mint uppercase">One-time code</p>
            <p v-if="totpDisplay" class="totp-digit mt-0.5 font-mono text-2xl font-semibold text-zinc-50">
              {{ formatTotp(totpDisplay.code) }}
              <span class="ml-2 align-middle text-xs font-normal text-zinc-500">refresh in {{ totpDisplay.remainingSecs }}s</span>
            </p>
            <p v-else class="mt-0.5 text-sm text-zinc-500">Computing code…</p>
          </div>
          <button v-if="totpDisplay" class="shrink-0 rounded-lg border border-line-2 bg-panel px-3 py-2 text-sm text-zinc-100 hover:border-accent" @click="copyText(totpDisplay.code, 'Code copied')">Copy</button>
        </div>

        <div v-if="selected.notes" class="mt-4 rounded-2xl border border-line bg-panel px-4 py-4">
          <p class="mb-2 text-xs font-medium tracking-wide text-zinc-500 uppercase">Notes</p>
          <p class="text-sm leading-relaxed whitespace-pre-wrap text-zinc-200">{{ selected.notes }}</p>
        </div>

        <p class="mt-4 flex items-center gap-1.5 text-xs text-zinc-600">
          <Clock class="h-3.5 w-3.5" />
          Created {{ formatDate(selected.createdAt) }} · Updated {{ formatDate(selected.updatedAt) }}
        </p>

        <!-- Danger zone -->
        <div class="mt-6 flex flex-wrap items-center gap-2 border-t border-line pt-5">
          <template v-if="!selected.deletedAt">
            <button class="flex items-center gap-2 rounded-lg border border-line-2 px-3.5 py-2 text-sm text-zinc-300 hover:bg-panel-3 hover:text-rose2" @click="onTrash(selected)">
              <Trash2 class="h-4 w-4" /> Move to trash
            </button>
          </template>
          <template v-else>
            <button
              class="flex items-center gap-2 rounded-lg px-3.5 py-2 text-sm font-medium text-white"
              :class="confirmPurgeId === selected.id ? 'bg-rose2' : 'border border-rose2/50 text-rose2 hover:bg-rose2/10'"
              @click="onPurge(selected)"
            >
              <XCircle class="h-4 w-4" />
              {{ confirmPurgeId === selected.id ? "Click again to delete forever" : "Delete forever" }}
            </button>
          </template>
        </div>
      </div>
    </section>
  </div>
</template>
