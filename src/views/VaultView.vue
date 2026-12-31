<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import {
  KeyRound,
  ShieldCheck,
  Star,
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
  Pin,
} from "lucide-vue-next";
import ConfirmDialog from "@/components/ConfirmDialog.vue";
import CopyGlyph from "@/components/CopyGlyph.vue";
import CountdownRing from "@/components/CountdownRing.vue";
import FieldRow from "@/components/FieldRow.vue";
import GroupIcon from "@/components/GroupIcon.vue";
import GroupMenu from "@/components/GroupMenu.vue";
import ItemAvatar from "@/components/ItemAvatar.vue";
import { useVaultStore } from "@/stores/vault";
import { useUiStore } from "@/stores/ui";
import { useSettingsStore } from "@/stores/settings";
import { useVaultListShortcuts } from "@/lib/shortcuts";
import { copyText } from "@/lib/clipboard";
import { openWebsite } from "@/lib/openUrl";
import { toast } from "@/lib/toast";
import { useCopied } from "@/lib/useCopied";
import { formatCardNumber, formatCode } from "@/lib/format";
import { formatDate, formatNumber } from "@/lib/i18n";
import type { ItemKind, RevealResult, VaultItem } from "@/lib/types";

const vault = useVaultStore();
const ui = useUiStore();
const settings = useSettingsStore();
const { t } = useI18n();

const selectedId = ref<string | null>(null);
/** Secrets of the selected item only, and which of them are on screen. */
const secrets = ref<(RevealResult & { id: string }) | null>(null);
const shown = ref({ password: false, cardNumber: false, cardCvc: false, totp: false });
const listEl = ref<HTMLElement | null>(null);
const totpDisplay = ref<{ code: string; remainingSecs: number; period: number } | null>(null);
const purgeTarget = ref<VaultItem | null>(null);
const confirmEmptyTrash = ref(false);
let tickTimer: ReturnType<typeof setInterval> | null = null;

const inTrash = computed(() => ui.filter === "trash");
const trashCount = computed(() => vault.items.filter((i) => i.deletedAt).length);
const activeGroup = computed(() => (ui.filter.startsWith("group:") ? ui.filter.slice("group:".length) : ""));
const listTitle = computed(() => {
  if (ui.filter === "trash") return t("vault.listTitleTrash");
  if (ui.filter === "favorites") return t("vault.listTitleFavorites");
  if (activeGroup.value) return activeGroup.value;
  if (ui.filter.startsWith("tag:")) return `#${ui.filter.slice("tag:".length)}`;
  return t("vault.listTitleAll");
});

const filtered = computed(() => {
  let list = vault.items;
  if (ui.filter === "trash") list = list.filter((i) => i.deletedAt);
  else if (ui.filter === "favorites") list = list.filter((i) => i.favorite && !i.deletedAt);
  else if (activeGroup.value) {
    list = list.filter((i) => i.folder === activeGroup.value && !i.deletedAt);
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
  // Pinned first, then the chosen order.
  return [...list].sort(
    (a, b) =>
      Number(!!b.pinned) - Number(!!a.pinned) ||
      (settings.sort === "updated" ? b.updatedAt - a.updatedAt : 0) ||
      a.title.localeCompare(b.title),
  );
});

const selected = computed<VaultItem | null>(
  () => filtered.value.find((i) => i.id === selectedId.value) ?? filtered.value[0] ?? null,
);

// A null id shows the first item on desktop and the list on small screens.
watch(filtered, (list) => {
  if (selectedId.value && !list.some((i) => i.id === selectedId.value)) {
    selectedId.value = null;
  }
});

watch(
  () => ui.filter,
  () => {
    selectedId.value = null;
  },
);

function kindLabel(kind: ItemKind): string {
  return t(`kinds.${kind}`);
}
const { copied: codeCopied, run: runCopy } = useCopied();

function subtitle(item: VaultItem): string {
  if (item.kind === "card") return item.cardNumber ? `•••• ${item.cardNumber.slice(-4)}` : t("vault.paymentCard");
  if (item.totp?.issuer || item.totp?.account) return item.totp.account || item.totp.issuer;
  return item.username ?? item.url ?? kindLabel(item.kind);
}

function subtitleLtr(item: VaultItem): boolean {
  if (item.kind === "card") return true;
  if (item.totp?.issuer || item.totp?.account) return !!item.totp.account;
  return !!(item.username ?? item.url);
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
  shown.value = { password: false, cardNumber: false, cardCvc: false, totp: false };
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

async function toggleReveal(field: "password" | "cardNumber" | "cardCvc") {
  const item = selected.value;
  if (!item) return;
  if (!shown.value[field] && !(await loadSecrets(item))) return;
  if (selected.value === item) shown.value[field] = !shown.value[field];
}

function maskedCardNumber(item: VaultItem): string {
  // The last four are known only once the secrets have crossed (or in demo mode).
  const number = (secrets.value?.cardNumber ?? item.cardNumber ?? "").replace(/\s+/g, "");
  return `•••• •••• •••• ${number.slice(-4) || "••••"}`;
}

async function copySecret(item: VaultItem, field: "password" | "cardNumber" | "cardCvc"): Promise<boolean> {
  const r = await loadSecrets(item);
  if (!r) return false;
  if (field === "password") {
    if (r.password) return copyText(r.password, t("copy.passwordCopied"));
    toast(t("copy.noPassword"), "error");
  } else if (field === "cardNumber" && r.cardNumber) {
    return copyText(r.cardNumber, t("copy.cardNumberCopied"));
  } else if (field === "cardCvc" && r.cardCvc) {
    return copyText(r.cardCvc, t("copy.cvcCopied"));
  }
  return false;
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
  const id = list[index].id;
  void nextTick(() => listEl.value?.querySelector(`[data-id="${CSS.escape(id)}"]`)?.scrollIntoView({ block: "nearest" }));
}

useVaultListShortcuts({
  move: moveSelection,
  copyPassword: () => {
    const item = selected.value;
    if (item?.kind === "login" && item.hasPassword) void copySecret(item, "password");
  },
});

// Dragging onto a sidebar group is a mouse gesture; on touch it would fight scrolling.
const canDrag = window.matchMedia("(hover: hover) and (pointer: fine)").matches;

function onDragStart(event: DragEvent, item: VaultItem) {
  if (!event.dataTransfer) return;
  event.dataTransfer.setData("application/x-clauth-item", item.id);
  event.dataTransfer.effectAllowed = "move";
}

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

</script>

<template>
  <div class="flex h-full min-h-0">
    <!-- List -->
    <section
      class="flex min-h-0 w-full shrink-0 flex-col md:w-[320px] md:border-e md:border-line"
      :class="selected && selectedId ? 'hidden md:flex' : 'flex'"
      :aria-label="t('vault.vaultItems')"
    >
      <div class="flex items-center gap-2 px-5 pt-1 pb-2">
        <h2 class="flex min-w-0 flex-1 items-center gap-2 text-lg font-semibold tracking-tight text-zinc-50">
          <GroupIcon v-if="activeGroup" :name="activeGroup" class="h-4.5 w-4.5" />
          <span class="truncate">{{ listTitle }}</span>
        </h2>
        <button v-if="inTrash && trashCount" class="btn btn-danger-ghost btn-sm" @click="confirmEmptyTrash = true">{{ t("vault.emptyTrash") }}</button>
        <select
          v-if="filtered.length > 1"
          v-model="settings.sort"
          class="select cursor-pointer rounded-lg border border-transparent bg-transparent py-1 ps-2 text-xs text-zinc-500 outline-none hover:text-zinc-200"
          :aria-label="t('vault.sortBy')"
        >
          <option value="name">{{ t("vault.sortName") }}</option>
          <option value="updated">{{ t("vault.sortUpdated") }}</option>
        </select>
      </div>

      <div v-if="filtered.length === 0" class="flex flex-1 flex-col items-center justify-center gap-3 px-8 pb-10 text-center md:hidden">
        <p class="text-base font-medium text-zinc-200">
          {{ ui.query ? t("common.nothingFound") : inTrash ? t("vault.trashEmpty") : t("vault.nothingHere") }}
        </p>
        <p class="text-sm text-zinc-500">
          {{ ui.query ? t("common.noMatch", { query: ui.query }) : inTrash ? t("vault.deletedWait") : t("vault.addFirst") }}
        </p>
        <button v-if="!ui.query && !inTrash" class="btn btn-primary btn-lg mt-2" @click="ui.openEditor({ item: null })">
          <Plus class="h-4 w-4" /> {{ t("vault.addSomething") }}
        </button>
      </div>

      <div v-show="filtered.length" ref="listEl" class="min-h-0 flex-1 overflow-y-auto">
        <ul class="space-y-1 px-2 pb-4">
          <li v-for="item in filtered" :key="item.id" :data-id="item.id" class="list-row">
            <button
              class="flex w-full cursor-pointer items-center gap-3 rounded-2xl px-3 py-3 text-start -outline-offset-2 transition-all duration-150 ease-soft active:scale-[0.99]"
              :class="selected?.id === item.id ? 'md:bg-panel-2 md:shadow-surface' : 'hover:bg-panel'"
              :draggable="canDrag && !item.deletedAt"
              @dragstart="onDragStart($event, item)"
              @click="selectedId = item.id"
            >
              <ItemAvatar :title="item.title" :kind="item.kind" />
              <span class="min-w-0 flex-1">
                <span class="flex items-center gap-1.5">
                  <span class="truncate text-[15px] font-medium text-zinc-100" dir="auto">{{ item.title }}</span>
                  <Pin v-if="item.pinned" class="h-3 w-3 shrink-0 fill-accent-2 text-accent-2" :aria-label="t('vault.pinned')" />
                  <Star v-if="item.favorite" class="h-3 w-3 shrink-0 fill-amber2 text-amber2" />
                </span>
                <span class="block truncate text-[13px] text-zinc-500" :dir="subtitleLtr(item) ? 'ltr' : 'auto'">{{ subtitle(item) }}</span>
              </span>
              <ShieldCheck v-if="item.hasTotp && item.kind !== 'totp'" class="h-4 w-4 shrink-0 text-zinc-600" :aria-label="t('vault.has2fa')" />
            </button>
          </li>
        </ul>
      </div>
    </section>

    <!-- Detail -->
    <section class="min-h-0 min-w-0 flex-1 overflow-y-auto" :class="selectedId ? 'block' : 'hidden md:block'" :aria-label="t('vault.itemDetails')">
      <div v-if="!selected" class="anim-fade flex h-full flex-col items-center justify-center gap-3 px-8 pb-16 text-center">
        <span class="mb-1 flex h-16 w-16 items-center justify-center rounded-2xl bg-panel text-accent-2 shadow-surface">
          <SearchX v-if="ui.query" class="h-7 w-7" />
          <Trash2 v-else-if="inTrash" class="h-7 w-7" />
          <KeyRound v-else class="h-7 w-7" />
        </span>
        <p class="text-lg font-semibold text-zinc-100">
          {{ ui.query ? t("common.nothingFound") : inTrash ? t("vault.trashEmpty") : t("vault.nothingHere") }}
        </p>
        <p class="max-w-xs text-sm text-zinc-500">
          {{ ui.query ? t("common.noMatch", { query: ui.query }) : inTrash ? t("vault.deletedWait") : t("vault.addFirst") }}
        </p>
        <button v-if="!ui.query && !inTrash" class="btn btn-primary btn-lg mt-2" @click="ui.openEditor({ item: null })">
          <Plus class="h-4 w-4" /> {{ t("vault.addSomething") }}
        </button>
      </div>

      <div v-else :key="selected.id" class="anim-fade mx-auto max-w-xl px-4 pt-2 pb-8 sm:px-8 sm:pt-6">
        <button class="btn btn-ghost btn-sm mb-4 -ms-2 md:hidden" @click="selectedId = null">
          <ChevronLeft class="h-4 w-4 rtl:rotate-180" /> {{ t("common.back") }}
        </button>

        <div class="flex items-center gap-4">
          <ItemAvatar :title="selected.title" :kind="selected.kind" size="lg" />
          <div class="min-w-0 flex-1">
            <h2 class="truncate text-2xl font-semibold tracking-tight text-zinc-50" dir="auto">{{ selected.title }}</h2>
            <p class="truncate text-sm text-zinc-500">{{ kindLabel(selected.kind) }}</p>
          </div>
          <button
            v-if="!selected.deletedAt"
            class="icon-btn"
            :title="selected.pinned ? t('vault.unpin') : t('vault.pinToTop')"
            :aria-label="selected.pinned ? t('vault.unpin') : t('vault.pinToTop')"
            :aria-pressed="!!selected.pinned"
            @click="vault.togglePinned(selected.id)"
          >
            <Pin class="h-4.5 w-4.5 transition-all duration-200" :class="selected.pinned ? 'fill-accent-2 text-accent-2' : ''" />
          </button>
          <button
            class="icon-btn"
            :title="selected.favorite ? t('vault.removeFromFavorites') : t('vault.addToFavorites')"
            :aria-label="selected.favorite ? t('vault.removeFromFavorites') : t('vault.addToFavorites')"
            @click="vault.toggleFavorite(selected.id)"
          >
            <Star class="h-4.5 w-4.5 transition-all duration-200" :class="selected.favorite ? 'fill-amber2 text-amber2' : ''" />
          </button>
          <button v-if="!selected.deletedAt" class="btn btn-secondary btn-sm" :title="t('vault.edit')" @click="ui.openEditor({ item: selected })">
            <Pencil class="h-3.5 w-3.5" /> {{ t("vault.edit") }}
          </button>
        </div>

        <div v-if="selected.deletedAt" class="mt-5 flex flex-wrap items-center gap-2 rounded-2xl bg-amber2/10 px-4 py-3 text-sm text-amber2">
          <Trash2 class="h-4 w-4" /> {{ t("vault.inTrash") }}
          <button class="btn btn-secondary btn-sm ms-auto" @click="vault.restoreItem(selected.id)">
            <RotateCcw class="h-3.5 w-3.5" /> {{ t("vault.restore") }}
          </button>
        </div>

        <!-- Fields -->
        <div
          v-if="selected.username || selected.url || selected.kind === 'card' || (selected.hasPassword && selected.kind === 'login')"
          class="panel mt-4 divide-y divide-line overflow-hidden"
        >
          <FieldRow
            v-if="selected.username"
            :label="t('vault.username')"
            :value="selected.username"
            ltr
            :copy="() => copyText(selected!.username!, t('copy.usernameCopied'))"
          />
          <FieldRow
            v-if="selected.hasPassword && selected.kind === 'login'"
            :label="t('vault.password')"
            mono
            ltr
            :value="shown.password && secrets?.password ? secrets.password : '••••••••••••'"
            :copy="() => copySecret(selected!, 'password')"
          >
            <button class="icon-btn" :title="shown.password ? t('vault.hidePassword') : t('vault.revealPassword')" :aria-label="shown.password ? t('vault.hidePassword') : t('vault.revealPassword')" @click="toggleReveal('password')">
              <EyeOff v-if="shown.password" class="h-4 w-4" />
              <Eye v-else class="h-4 w-4" />
            </button>
          </FieldRow>

          <template v-if="selected.kind === 'card'">
            <FieldRow v-if="selected.cardholderName" :label="t('vault.nameOnCard')" :value="selected.cardholderName" />
            <FieldRow
              v-if="selected.hasPassword"
              :label="t('vault.cardNumber')"
              mono
              ltr
              :value="shown.cardNumber && secrets?.cardNumber ? formatCardNumber(secrets.cardNumber) : maskedCardNumber(selected)"
              :copy="() => copySecret(selected!, 'cardNumber')"
            >
              <button class="icon-btn" :title="shown.cardNumber ? t('vault.hideCardNumber') : t('vault.revealCardNumber')" :aria-label="shown.cardNumber ? t('vault.hideCardNumber') : t('vault.revealCardNumber')" @click="toggleReveal('cardNumber')">
                <EyeOff v-if="shown.cardNumber" class="h-4 w-4" />
                <Eye v-else class="h-4 w-4" />
              </button>
            </FieldRow>
            <FieldRow v-if="selected.cardExpiry" :label="t('vault.expiry')" mono ltr :value="selected.cardExpiry" />
            <FieldRow
              v-if="selected.hasPassword"
              :label="t('vault.cvc')"
              mono
              ltr
              :value="shown.cardCvc && secrets?.cardCvc ? secrets.cardCvc : '•••'"
              :copy="() => copySecret(selected!, 'cardCvc')"
            >
              <button class="icon-btn" :title="shown.cardCvc ? t('vault.hideCvc') : t('vault.revealCvc')" :aria-label="shown.cardCvc ? t('vault.hideCvc') : t('vault.revealCvc')" @click="toggleReveal('cardCvc')">
                <EyeOff v-if="shown.cardCvc" class="h-4 w-4" />
                <Eye v-else class="h-4 w-4" />
              </button>
            </FieldRow>
          </template>

          <FieldRow v-if="selected.url" :label="t('vault.website')" :value="selected.url" ltr :copy="() => copyText(selected!.url!, t('copy.websiteCopied'))">
            <button class="icon-btn" :title="t('vault.openWebsite')" :aria-label="t('vault.openWebsite')" @click="openWebsite(selected.url!)"><ExternalLink class="h-4 w-4 rtl:rotate-180" /></button>
          </FieldRow>
        </div>

        <div v-if="selected.notes" class="panel mt-4 px-5 py-4">
          <p v-if="selected.kind !== 'note'" class="mb-1 text-xs text-zinc-500">{{ t("vault.notes") }}</p>
          <p class="text-[15px] leading-relaxed break-words whitespace-pre-wrap text-zinc-200" dir="auto">{{ selected.notes }}</p>
        </div>

        <div v-if="!selected.deletedAt || selected.folder || selected.tags.length" class="mt-4 flex flex-wrap items-center gap-1.5">
          <GroupMenu v-if="!selected.deletedAt" :item="selected" />
          <span v-else-if="selected.folder" class="rounded-lg bg-panel-2 px-2.5 py-1 text-xs text-zinc-300">{{ selected.folder }}</span>
          <span v-for="t in selected.tags" :key="t" class="rounded-lg bg-accent-soft px-2.5 py-1 text-xs text-accent-2">#{{ t }}</span>
        </div>

        <!-- One-time code, hidden until asked for; copying does not reveal it -->
        <div v-if="selected.hasTotp || selected.kind === 'totp'" class="panel mt-4 flex items-center gap-3 px-5 py-4">
          <div class="min-w-0 flex-1">
            <p class="text-xs" :class="codeCopied ? 'text-mint' : 'text-zinc-500'">{{ codeCopied ? t("common.copied") : t("kinds.totp") }}</p>
            <p class="totp-digit mt-0.5 font-mono text-3xl font-semibold text-zinc-50" dir="ltr">
              {{ shown.totp && totpDisplay ? formatCode(totpDisplay.code) : "••• •••" }}
            </p>
          </div>
          <CountdownRing v-if="totpDisplay" :remaining="totpDisplay.remainingSecs" :period="totpDisplay.period" :size="44" />
          <button class="icon-btn" :title="shown.totp ? t('vault.hideCode') : t('vault.showCode')" :aria-label="shown.totp ? t('vault.hideCode') : t('vault.showCode')" @click="shown.totp = !shown.totp">
            <EyeOff v-if="shown.totp" class="h-4 w-4" />
            <Eye v-else class="h-4 w-4" />
          </button>
          <button class="icon-btn" :title="t('vault.copyCode')" :aria-label="t('vault.copyCode')" @click="totpDisplay && runCopy('code', () => copyText(totpDisplay!.code, t('copy.codeCopied')))">
            <CopyGlyph :copied="!!codeCopied" />
          </button>
        </div>

        <div class="mt-8 flex flex-wrap items-center justify-between gap-2">
          <p class="text-xs text-zinc-600">{{ t("vault.updated", { date: formatDate(selected.updatedAt) }) }}</p>
          <button v-if="!selected.deletedAt" class="btn btn-ghost btn-sm text-zinc-500" @click="onTrash(selected)">
            <Trash2 class="h-3.5 w-3.5" /> {{ t("vault.moveToTrash") }}
          </button>
          <button v-else class="btn btn-danger-ghost btn-sm" @click="purgeTarget = selected">
            <XCircle class="h-3.5 w-3.5" /> {{ t("vault.deleteForever") }}
          </button>
        </div>
      </div>
    </section>

    <ConfirmDialog
      v-if="purgeTarget"
      :title="t('vault.deleteForeverTitle', { title: purgeTarget.title })"
      :message="t('vault.cannotUndo')"
      :confirm-label="t('vault.deleteForever')"
      @confirm="onPurge"
      @cancel="purgeTarget = null"
    />
    <ConfirmDialog
      v-if="confirmEmptyTrash"
      :title="t('vault.emptyTrashTitle')"
      :message="t('vault.emptyTrashConfirm', { count: formatNumber(trashCount) }, trashCount)"
      :confirm-label="t('vault.emptyTrash')"
      @confirm="onEmptyTrash"
      @cancel="confirmEmptyTrash = false"
    />
  </div>
</template>
