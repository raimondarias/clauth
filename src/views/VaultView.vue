<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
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
import ConfirmDialog from "@/components/ConfirmDialog.vue";
import { useVaultStore } from "@/stores/vault";
import { useUiStore } from "@/stores/ui";
import { useSettingsStore } from "@/stores/settings";
import { useVaultListShortcuts } from "@/lib/shortcuts";
import { copyText } from "@/lib/clipboard";
import { openWebsite } from "@/lib/openUrl";
import { toast } from "@/lib/toast";
import type { ItemKind, RevealResult, VaultItem } from "@/lib/types";

const vault = useVaultStore();
const ui = useUiStore();
const settings = useSettingsStore();

const selectedId = ref<string | null>(null);
/** Secrets of the selected item only, and which of them are on screen. */
const secrets = ref<(RevealResult & { id: string }) | null>(null);
const shown = ref({ password: false, cardNumber: false, cardCvc: false });
const listEl = ref<HTMLElement | null>(null);
const totpDisplay = ref<{ code: string; remainingSecs: number; period: number } | null>(null);
const purgeTarget = ref<VaultItem | null>(null);
const confirmEmptyTrash = ref(false);
let tickTimer: ReturnType<typeof setInterval> | null = null;

const inTrash = computed(() => ui.filter === "trash");
const trashCount = computed(() => vault.items.filter((i) => i.deletedAt).length);
const listTitle = computed(() => {
  if (ui.filter === "trash") return "Trash";
  if (ui.filter === "favorites") return "Favorites";
  if (ui.filter.startsWith("folder:")) return ui.filter.slice("folder:".length);
  if (ui.filter.startsWith("tag:")) return `#${ui.filter.slice("tag:".length)}`;
  return "All items";
});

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
  // Favorites first, then the chosen order.
  return [...list].sort(
    (a, b) =>
      Number(b.favorite) - Number(a.favorite) ||
      (settings.sort === "updated" ? b.updatedAt - a.updatedAt : 0) ||
      a.title.localeCompare(b.title),
  );
});

const selected = computed<VaultItem | null>(
  () => filtered.value.find((i) => i.id === selectedId.value) ?? filtered.value[0] ?? null,
);

watch(filtered, (list) => {
  if (!list.some((i) => i.id === selectedId.value)) {
    selectedId.value = list[0]?.id ?? null;
  }
});

watch(
  () => ui.filter,
  () => {
    selectedId.value = null;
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

// Revealed secrets are cached only while the same, unmodified item is
// selected: keeping them longer would show or copy a stale password.
watch(selected, () => {
  secrets.value = null;
  shown.value = { password: false, cardNumber: false, cardCvc: false };
  purgeTarget.value = null;
  void refreshTotp();
});

/** Cached only if `item` is still selected once the secrets arrive. */
async function loadSecrets(item: VaultItem): Promise<RevealResult | null> {
  if (secrets.value?.id === item.id) return secrets.value;
  try {
    const r = await vault.reveal(item.id);
    if (selected.value === item) secrets.value = { ...r, id: item.id };
    return r;
  } catch (e) {
    toast(vault.errMessage(e), "error");
    return null;
  }
}

async function toggleReveal(field: keyof typeof shown.value) {
  const item = selected.value;
  if (!item) return;
  if (!shown.value[field] && !(await loadSecrets(item))) return;
  if (selected.value === item) shown.value[field] = !shown.value[field];
}

function groupDigits(value: string): string {
  return value.replace(/\s+/g, "").replace(/(.{4})(?=.)/g, "$1 ");
}

function maskedCardNumber(item: VaultItem): string {
  // The last four are known only once the secrets have crossed (or in demo mode).
  const number = (secrets.value?.cardNumber ?? item.cardNumber ?? "").replace(/\s+/g, "");
  return `•••• •••• •••• ${number.slice(-4) || "••••"}`;
}

async function copySecret(item: VaultItem, field: "password" | "cardNumber" | "cardCvc" | "url" | "username") {
  if (field === "username") {
    if (item.username) await copyText(item.username, "Username copied");
    return;
  }
  if (field === "url") {
    if (item.url) await copyText(item.url, "URL copied");
    return;
  }
  const r = await loadSecrets(item);
  if (!r) return;
  if (field === "password") {
    if (r.password) await copyText(r.password, "Password copied");
    else toast("No password stored", "error");
  } else if (field === "cardNumber" && r.cardNumber) {
    await copyText(r.cardNumber, "Card number copied");
  } else if (field === "cardCvc" && r.cardCvc) {
    await copyText(r.cardCvc, "CVC copied");
  }
}

function moveSelection(delta: 1 | -1) {
  const list = filtered.value;
  if (!list.length) return;
  const current = list.findIndex((i) => i.id === selected.value?.id);
  const index = Math.min(Math.max(current + delta, 0), list.length - 1);
  selectedId.value = list[index].id;
  // A focused row button would swallow Enter and reselect the old item.
  const active = document.activeElement as HTMLElement | null;
  if (active && listEl.value?.contains(active)) active.blur();
  void nextTick(() => listEl.value?.children[index]?.scrollIntoView({ block: "nearest" }));
}

useVaultListShortcuts({
  move: moveSelection,
  copyPassword: () => {
    const item = selected.value;
    if (item?.kind === "login" && item.hasPassword) void copySecret(item, "password");
  },
});

async function onTrash(item: VaultItem) {
  await vault.trashItem(item.id);
}

async function onPurge() {
  const item = purgeTarget.value;
  purgeTarget.value = null;
  if (!item) return;
  try {
    await vault.purgeItem(item.id);
  } catch (e) {
    toast(vault.errMessage(e), "error");
  }
}

async function onEmptyTrash() {
  confirmEmptyTrash.value = false;
  try {
    await vault.emptyTrash();
  } catch (e) {
    toast(vault.errMessage(e), "error");
  }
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
      <div class="flex flex-wrap items-center gap-2 border-b border-line px-4 py-2">
        <h2 class="flex min-w-0 flex-1 items-center gap-1 text-sm font-semibold text-zinc-100">
          <span class="truncate">{{ listTitle }}</span>
          <span class="font-normal text-zinc-500">{{ filtered.length }}</span>
        </h2>
        <select v-model="settings.sort" class="field select w-auto py-1.5 text-xs" aria-label="Sort by">
          <option value="name">Name</option>
          <option value="updated">Recently updated</option>
        </select>
        <button v-if="inTrash && trashCount" class="btn btn-danger-ghost btn-sm" @click="confirmEmptyTrash = true">Empty trash</button>
        <button v-if="!inTrash" class="text-xs text-accent-2 hover:text-white sm:hidden" @click="ui.openEditor({ item: null, kind: 'login' })">+ New</button>
      </div>

      <div v-if="filtered.length === 0" class="flex flex-1 flex-col items-center justify-center gap-3 px-6 text-center">
        <SearchX v-if="ui.query" class="h-8 w-8 text-zinc-600" />
        <p class="text-sm text-zinc-400">
          {{ ui.query ? `No results for “${ui.query}”.` : inTrash ? "Trash is empty." : "Vault is empty." }}
        </p>
        <p v-if="!ui.query && !inTrash" class="text-xs text-zinc-600">Add a login, card, note or 2FA code.</p>
        <button
          v-if="!ui.query && !inTrash"
          class="btn btn-primary mt-1"
          @click="ui.openEditor({ item: null, kind: 'login' })"
        >
          <Plus class="h-4 w-4" /> Add item
        </button>
      </div>

      <ul v-else ref="listEl" class="min-h-0 flex-1 overflow-y-auto p-2">
        <li v-for="item in filtered" :key="item.id">
          <button
            class="flex w-full cursor-pointer items-center gap-3 rounded-xl px-3 py-2.5 text-left transition-all duration-150 ease-out active:scale-[0.99]"
            :class="selected?.id === item.id ? 'bg-panel-3 shadow-lift' : 'hover:bg-panel-2'"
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
        <p class="text-sm text-zinc-500">Select an item.</p>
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
            <button class="icon-btn" :title="selected.favorite ? 'Favorite' : 'Add to favorites'" @click="vault.toggleFavorite(selected.id)">
              <Star class="h-4.5 w-4.5 transition-all duration-200" :class="selected.favorite ? 'fill-amber2 text-amber2' : ''" />
            </button>
            <button v-if="!selected.deletedAt" class="icon-btn" title="Edit" @click="ui.openEditor({ item: selected })">
              <Pencil class="h-4.5 w-4.5" />
            </button>
          </div>
        </div>

        <div v-if="selected.deletedAt" class="mt-4 flex flex-wrap items-center gap-2 rounded-xl border border-amber2/30 bg-amber2/10 px-4 py-3 text-sm text-amber2">
          <Trash2 class="h-4 w-4" /> In trash.
          <button class="btn btn-secondary btn-sm ml-auto" @click="vault.restoreItem(selected.id)">
            <RotateCcw class="h-3.5 w-3.5" /> Restore
          </button>
        </div>

        <!-- Fields -->
        <dl class="mt-6 divide-y divide-line overflow-hidden rounded-2xl border border-line bg-panel">
          <div v-if="selected.username" class="flex min-w-0 items-center gap-3 px-4 py-3.5">
            <dt class="w-24 shrink-0 text-xs font-medium tracking-wide text-zinc-500 uppercase">Username</dt>
            <dd class="min-w-0 flex-1 truncate text-sm text-zinc-100">{{ selected.username }}</dd>
            <button class="icon-btn" title="Copy" @click="copySecret(selected, 'username')"><Copy class="h-4 w-4" /></button>
          </div>

          <div v-if="selected.hasPassword && selected.kind === 'login'" class="flex min-w-0 items-center gap-3 px-4 py-3.5">
            <dt class="w-24 shrink-0 text-xs font-medium tracking-wide text-zinc-500 uppercase">Password</dt>
            <dd class="min-w-0 flex-1 truncate font-mono text-sm text-zinc-100">
              {{ shown.password && secrets?.password ? secrets.password : "••••••••••••" }}
            </dd>
            <button class="icon-btn" :title="shown.password ? 'Hide password' : 'Reveal password'" @click="toggleReveal('password')">
              <EyeOff v-if="shown.password" class="h-4 w-4" />
              <Eye v-else class="h-4 w-4" />
            </button>
            <button class="icon-btn" title="Copy" @click="copySecret(selected, 'password')"><Copy class="h-4 w-4" /></button>
          </div>

          <div v-if="selected.url" class="flex min-w-0 items-center gap-3 px-4 py-3.5">
            <dt class="w-24 shrink-0 text-xs font-medium tracking-wide text-zinc-500 uppercase">Website</dt>
            <dd class="min-w-0 flex-1 truncate text-sm text-accent-2">{{ selected.url }}</dd>
            <button class="icon-btn" title="Open" @click="openWebsite(selected.url!)"><ExternalLink class="h-4 w-4" /></button>
            <button class="icon-btn" title="Copy" @click="copySecret(selected, 'url')"><Copy class="h-4 w-4" /></button>
          </div>

          <template v-if="selected.kind === 'card'">
            <div v-if="selected.cardholderName" class="flex min-w-0 items-center gap-3 px-4 py-3.5">
              <dt class="w-24 shrink-0 text-xs font-medium tracking-wide text-zinc-500 uppercase">Name</dt>
              <dd class="min-w-0 flex-1 truncate text-sm text-zinc-100">{{ selected.cardholderName }}</dd>
            </div>
            <div v-if="selected.hasPassword" class="flex min-w-0 items-center gap-3 px-4 py-3.5">
              <dt class="w-24 shrink-0 text-xs font-medium tracking-wide text-zinc-500 uppercase">Number</dt>
              <dd class="min-w-0 flex-1 font-mono text-sm break-words text-zinc-100">
                {{ shown.cardNumber && secrets?.cardNumber ? groupDigits(secrets.cardNumber) : maskedCardNumber(selected) }}
              </dd>
              <button class="icon-btn" :title="shown.cardNumber ? 'Hide card number' : 'Reveal card number'" @click="toggleReveal('cardNumber')">
                <EyeOff v-if="shown.cardNumber" class="h-4 w-4" />
                <Eye v-else class="h-4 w-4" />
              </button>
              <button class="icon-btn" title="Copy card number" @click="copySecret(selected, 'cardNumber')"><Copy class="h-4 w-4" /></button>
            </div>
            <div v-if="selected.cardExpiry" class="flex min-w-0 items-center gap-3 px-4 py-3.5">
              <dt class="w-24 shrink-0 text-xs font-medium tracking-wide text-zinc-500 uppercase">Expiry</dt>
              <dd class="flex-1 font-mono text-sm text-zinc-100">{{ selected.cardExpiry }}</dd>
            </div>
            <div v-if="selected.hasPassword" class="flex min-w-0 items-center gap-3 px-4 py-3.5">
              <dt class="w-24 shrink-0 text-xs font-medium tracking-wide text-zinc-500 uppercase">CVC</dt>
              <dd class="min-w-0 flex-1 font-mono text-sm break-all text-zinc-100">{{ shown.cardCvc && secrets?.cardCvc ? secrets.cardCvc : "•••" }}</dd>
              <button class="icon-btn" :title="shown.cardCvc ? 'Hide CVC' : 'Reveal CVC'" @click="toggleReveal('cardCvc')">
                <EyeOff v-if="shown.cardCvc" class="h-4 w-4" />
                <Eye v-else class="h-4 w-4" />
              </button>
              <button class="icon-btn" title="Copy CVC" @click="copySecret(selected, 'cardCvc')"><Copy class="h-4 w-4" /></button>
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
              <span class="ml-2 align-middle text-xs font-normal text-zinc-500">{{ totpDisplay.remainingSecs }}s left</span>
            </p>
            <p v-else class="mt-0.5 text-sm text-zinc-500">Loading…</p>
          </div>
          <button v-if="totpDisplay" class="btn btn-secondary btn-sm shrink-0" @click="copyText(totpDisplay.code, 'Code copied')">Copy</button>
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
            <button class="btn btn-secondary" @click="onTrash(selected)">
              <Trash2 class="h-4 w-4" /> Move to trash
            </button>
          </template>
          <template v-else>
            <button class="btn btn-danger-ghost" @click="purgeTarget = selected">
              <XCircle class="h-4 w-4" /> Delete forever
            </button>
          </template>
        </div>
      </div>
    </section>

    <ConfirmDialog
      v-if="purgeTarget"
      :title="`Delete “${purgeTarget.title}” forever?`"
      message="This cannot be undone."
      confirm-label="Delete forever"
      @confirm="onPurge"
      @cancel="purgeTarget = null"
    />
    <ConfirmDialog
      v-if="confirmEmptyTrash"
      title="Empty trash?"
      :message="`${trashCount} item${trashCount === 1 ? '' : 's'} will be permanently deleted. This cannot be undone.`"
      confirm-label="Empty trash"
      @confirm="onEmptyTrash"
      @cancel="confirmEmptyTrash = false"
    />
  </div>
</template>
