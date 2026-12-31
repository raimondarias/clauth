<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { ShieldCheck, Plus, Pencil, Trash2, SearchX, Eye, EyeOff, Pin, PinOff } from "lucide-vue-next";
import CopyGlyph from "@/components/CopyGlyph.vue";
import CountdownRing from "@/components/CountdownRing.vue";
import GroupIcon from "@/components/GroupIcon.vue";
import ItemAvatar from "@/components/ItemAvatar.vue";
import { useVaultStore } from "@/stores/vault";
import { useUiStore } from "@/stores/ui";
import { copyText } from "@/lib/clipboard";
import { toast } from "@/lib/toast";
import { formatCode } from "@/lib/format";
import { useCopied } from "@/lib/useCopied";
import type { TotpNow, VaultItem } from "@/lib/types";

const vault = useVaultStore();
const ui = useUiStore();
const { t } = useI18n();
const { copied, run } = useCopied();

const codes = ref<Record<string, TotpNow>>({});
let timer: ReturnType<typeof setInterval> | null = null;

/** Codes are hidden until asked for; leaving the page hides them again. */
const shown = ref(new Set<string>());

function toggleShown(id: string) {
  if (!shown.value.delete(id)) shown.value.add(id);
}

// Pinned first; the sort is stable, so the rest keep their order.
const totpItems = computed(() =>
  vault.items
    .filter((i) => !i.deletedAt && (i.kind === "totp" || i.hasTotp))
    .sort((a, b) => Number(!!b.pinned) - Number(!!a.pinned)),
);

const codeGroups = computed(() => vault.groups.filter((g) => totpItems.value.some((i) => i.folder === g.name)));

watch(
  () => codeGroups.value.map((g) => g.name),
  (names) => {
    if (ui.codesGroup && !names.includes(ui.codesGroup)) ui.codesGroup = "";
  },
  { immediate: true },
);

const filtered = computed(() => {
  const list = ui.codesGroup ? totpItems.value.filter((i) => i.folder === ui.codesGroup) : totpItems.value;
  const q = ui.query.trim().toLowerCase();
  if (!q) return list;
  return list.filter((i) =>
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

// A newly added code must not wait for the next tick.
vault.$subscribe(() => {
  if (totpItems.value.some((i) => !codes.value[i.id])) void refreshAll();
});

function displayName(item: VaultItem): string {
  return item.totp?.issuer?.trim() || item.title;
}

function subtitle(item: VaultItem): string {
  return item.totp?.account?.trim() || item.username || (item.title !== displayName(item) ? item.title : "");
}

function subtitleLtr(item: VaultItem): boolean {
  return !!(item.totp?.account?.trim() || item.username);
}

async function copyCode(item: VaultItem): Promise<boolean> {
  const code = codes.value[item.id]?.code;
  if (code) return copyText(code, t("copy.codeCopied"));
  toast(t("auth.codeNotReady"), "error");
  return false;
}
</script>

<template>
  <div class="flex h-full flex-col overflow-y-auto">
    <div class="mx-auto flex w-full max-w-4xl flex-1 flex-col px-4 pt-2 pb-8 sm:px-6">
      <div class="flex items-center justify-between gap-3">
        <h1 class="page-title">{{ t("nav.authenticator") }}</h1>
        <button v-if="totpItems.length" class="btn btn-primary" @click="ui.openEditor({ item: null, kind: 'totp' })">
          <Plus class="h-4 w-4" /> {{ t("auth.addCode") }}
        </button>
      </div>

      <div v-if="codeGroups.length" role="group" :aria-label="t('auth.filterByGroup')" class="-mx-1 mt-3 flex shrink-0 gap-1.5 overflow-x-auto p-1">
        <button
          v-for="name in ['', ...codeGroups.map((g) => g.name)]"
          :key="name"
          type="button"
          class="flex shrink-0 cursor-pointer items-center gap-1.5 rounded-full border px-3 py-1.5 text-[13px] whitespace-nowrap transition-colors"
          :class="ui.codesGroup === name ? 'border-accent bg-accent-soft text-white' : 'border-transparent bg-panel text-zinc-400 hover:bg-panel-2 hover:text-zinc-100'"
          :aria-pressed="ui.codesGroup === name"
          @click="ui.codesGroup = name"
        >
          <GroupIcon v-if="name" :name="name" class="h-3.5 w-3.5" />
          {{ name || t("auth.all") }}
        </button>
      </div>

      <div v-if="filtered.length === 0" class="anim-fade flex flex-1 flex-col items-center justify-center gap-3 px-4 py-12 text-center">
        <span class="mb-1 flex h-16 w-16 items-center justify-center rounded-2xl bg-panel text-mint shadow-surface">
          <SearchX v-if="ui.query" class="h-7 w-7" />
          <ShieldCheck v-else class="h-7 w-7" />
        </span>
        <p class="text-lg font-semibold text-zinc-100">{{ ui.query ? t("common.nothingFound") : t("auth.noCodesYet") }}</p>
        <p class="max-w-sm text-sm leading-relaxed text-zinc-500">
          {{ ui.query ? t("common.noMatch", { query: ui.query }) : t("auth.emptyBody") }}
        </p>
        <button v-if="!ui.query" class="btn btn-primary btn-lg mt-2" @click="ui.openEditor({ item: null, kind: 'totp' })">
          <Plus class="h-4 w-4" /> {{ t("auth.addFirstCode") }}
        </button>
      </div>

      <div v-else class="mt-5 grid grid-cols-1 gap-3 sm:grid-cols-2 xl:grid-cols-3">
        <article v-for="item in filtered" :key="item.id" class="lift group panel relative min-w-0 p-4 hover:bg-panel-2">
          <button
            type="button"
            class="absolute inset-0 z-0 cursor-pointer rounded-2xl"
            :aria-label="t('auth.copyCodeFor', { name: displayName(item) })"
            @click="run(item.id, () => copyCode(item))"
          />
          <div class="pointer-events-none flex items-center gap-3">
            <ItemAvatar :title="displayName(item)" kind="totp" />
            <div class="min-w-0 flex-1">
              <h2 class="flex items-center gap-1.5 text-[15px] font-semibold text-zinc-100">
                <span class="truncate" dir="auto">{{ displayName(item) }}</span>
                <Pin v-if="item.pinned" class="h-3 w-3 shrink-0 fill-accent-2 text-accent-2" :aria-label="t('vault.pinned')" />
              </h2>
              <p class="truncate text-[13px] text-zinc-500" :dir="subtitleLtr(item) ? 'ltr' : 'auto'">{{ subtitle(item) }}</p>
            </div>
            <div class="pointer-events-auto relative z-10 flex shrink-0 transition-opacity duration-150 focus-within:opacity-100 group-hover:opacity-100 [@media(hover:hover)]:opacity-0">
              <button class="icon-btn h-8 w-8" :title="item.pinned ? t('vault.unpin') : t('vault.pinToTop')" :aria-label="item.pinned ? t('vault.unpin') : t('vault.pinToTop')" @click="vault.togglePinned(item.id)">
                <PinOff v-if="item.pinned" class="h-3.5 w-3.5" />
                <Pin v-else class="h-3.5 w-3.5" />
              </button>
              <button class="icon-btn h-8 w-8" :title="t('vault.edit')" :aria-label="t('vault.edit')" @click="ui.openEditor({ item })"><Pencil class="h-3.5 w-3.5" /></button>
              <button class="icon-btn icon-btn-danger h-8 w-8" :title="t('auth.moveToTrash')" :aria-label="t('auth.moveToTrash')" @click="vault.trashItem(item.id)"><Trash2 class="h-3.5 w-3.5" /></button>
            </div>
          </div>

          <div class="pointer-events-none mt-4 flex items-end justify-between gap-2">
            <p class="totp-digit font-mono text-[32px] leading-none font-semibold text-zinc-50" dir="ltr">
              {{ shown.has(item.id) && codes[item.id] ? formatCode(codes[item.id].code) : "••• •••" }}
            </p>
            <button
              type="button"
              class="icon-btn pointer-events-auto relative z-10 ms-auto h-9 w-9"
              :title="shown.has(item.id) ? t('vault.hideCode') : t('vault.showCode')"
              :aria-label="shown.has(item.id) ? t('vault.hideCode') : t('vault.showCode')"
              @click="toggleShown(item.id)"
            >
              <EyeOff v-if="shown.has(item.id)" class="h-4 w-4" />
              <Eye v-else class="h-4 w-4" />
            </button>
            <CountdownRing v-if="codes[item.id]" :remaining="codes[item.id].remainingSecs" :period="codes[item.id].period" />
          </div>
          <p class="pointer-events-none mt-2 flex items-center gap-1.5 text-xs" :class="copied === item.id ? 'text-mint' : 'text-zinc-600'">
            <CopyGlyph :copied="copied === item.id" />
            {{ copied === item.id ? t("common.copied") : t("auth.clickToCopy") }}
          </p>
        </article>
      </div>
    </div>
  </div>
</template>
