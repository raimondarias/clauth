<script setup lang="ts">
import { computed, nextTick, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import ItemAvatar from "./ItemAvatar.vue";
import { useVaultStore } from "@/stores/vault";
import { useUiStore } from "@/stores/ui";
import { useDialog } from "@/lib/useDialog";
import { isMac, modShortcut } from "@/lib/shortcuts";
import { copyText } from "@/lib/clipboard";
import { toast } from "@/lib/toast";
import type { VaultItem } from "@/lib/types";

const MAX_RESULTS = 50;

const vault = useVaultStore();
const ui = useUiStore();
const { t } = useI18n();

const dialog = ref<HTMLElement | null>(null);
const list = ref<HTMLElement | null>(null);
const query = ref("");
const index = ref(0);
let working = false;

function close() {
  ui.quickSearchOpen = false;
}

useDialog(dialog, { onEscape: close });

const results = computed(() => {
  const q = query.value.trim().toLowerCase();
  return vault.items
    .filter(
      (i) =>
        !i.deletedAt &&
        (!q ||
          [i.title, i.username ?? "", i.url ?? "", i.folder ?? "", i.tags.join(" "), i.totp?.issuer ?? "", i.totp?.account ?? ""]
            .join(" ")
            .toLowerCase()
            .includes(q)),
    )
    .sort((a, b) => Number(!!b.pinned) - Number(!!a.pinned) || Number(b.favorite) - Number(a.favorite) || a.title.localeCompare(b.title))
    .slice(0, MAX_RESULTS);
});
const active = computed<VaultItem | undefined>(() => results.value[index.value]);

watch(query, () => (index.value = 0));

async function move(delta: 1 | -1) {
  const count = results.value.length;
  if (!count) return;
  index.value = (index.value + delta + count) % count;
  await nextTick();
  list.value?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: "nearest" });
}

function subtitle(item: VaultItem): string {
  return item.totp?.account || item.username || item.url || item.folder || "";
}

function subtitleLtr(item: VaultItem): boolean {
  return !!(item.totp?.account || item.username || item.url);
}

function hint(item: VaultItem): string {
  if (item.kind === "login" && item.hasPassword) return t("quickSearch.copyPassword");
  if (item.kind === "totp") return t("quickSearch.copyCode");
  return t("quickSearch.open");
}

async function copyCode(item: VaultItem) {
  const { code } = await vault.totpNow(item.id);
  // Locked while waiting: nothing may reach the clipboard.
  if (vault.unlocked && (await copyText(code, t("copy.codeCopied")))) close();
}

async function copyPassword(item: VaultItem) {
  const { password } = await vault.reveal(item.id);
  if (!vault.unlocked) return;
  if (!password) toast(t("copy.noPassword"), "error");
  else if (await copyText(password, t("copy.passwordCopied"))) close();
}

async function openItem(item: VaultItem) {
  // Opening another item would throw away what is being edited.
  if (ui.editor || ui.groupEditor) {
    toast(t("quickSearch.finishEditing"), "info");
    return;
  }
  close();
  // Let the palette hand focus back before the editor takes it.
  await nextTick();
  ui.openEditor({ item });
}

async function run(item: VaultItem | undefined, code = false) {
  if (!item || working) return;
  working = true;
  try {
    if (code) {
      if (item.hasTotp) await copyCode(item);
      else toast(t("quickSearch.no2fa"), "info");
    } else if (item.kind === "login" && item.hasPassword) await copyPassword(item);
    else if (item.kind === "totp") await copyCode(item);
    else await openItem(item);
  } catch (e) {
    toast(vault.errMessage(e), "error");
  } finally {
    working = false;
  }
}

function onKeydown(e: KeyboardEvent) {
  if (e.isComposing) return;
  if (e.key === "ArrowDown" || e.key === "ArrowUp") {
    e.preventDefault();
    void move(e.key === "ArrowDown" ? 1 : -1);
  } else if (e.key === "Enter") {
    e.preventDefault();
    if (!e.repeat) void run(active.value, isMac ? e.metaKey : e.ctrlKey);
  }
}
</script>

<template>
  <div class="overlay anim-fade z-[65] items-start p-3 pt-[10dvh] sm:items-start" @click.self="close">
    <div ref="dialog" class="anim-pop flex max-h-[75dvh] w-full max-w-lg flex-col overflow-hidden rounded-2xl bg-panel shadow-pop" role="dialog" aria-modal="true" :aria-label="t('quickSearch.title')">
      <div class="p-3">
        <input
          v-model="query"
          type="text"
          class="field"
          :placeholder="t('quickSearch.placeholder')"
          :aria-label="t('quickSearch.title')"
          role="combobox"
          aria-expanded="true"
          aria-controls="quick-results"
          :aria-activedescendant="active ? `quick-${active.id}` : undefined"
          autocomplete="off"
          spellcheck="false"
          @keydown="onKeydown"
        />
      </div>
      <ul id="quick-results" ref="list" role="listbox" :aria-label="t('quickSearch.results')" class="min-h-0 flex-1 overflow-y-auto px-2 pb-2">
        <li
          v-for="(item, i) in results"
          :id="`quick-${item.id}`"
          :key="item.id"
          role="option"
          :aria-selected="i === index"
          class="flex cursor-pointer items-center gap-3 rounded-xl px-2 py-2"
          :class="i === index ? 'bg-accent-soft' : ''"
          @mousemove="index = i"
          @mousedown.prevent
          @click="run(item)"
        >
          <ItemAvatar :title="item.title" :kind="item.kind" />
          <span class="min-w-0 flex-1">
            <span class="block truncate text-[15px] text-zinc-100" dir="auto">{{ item.title }}</span>
            <span class="block truncate text-[13px] text-zinc-500" :dir="subtitleLtr(item) ? 'ltr' : 'auto'">{{ subtitle(item) }}</span>
          </span>
          <span v-if="i === index" class="shrink-0 text-xs text-zinc-400">{{ hint(item) }}</span>
        </li>
      </ul>
      <p v-if="!results.length" class="px-4 pb-5 text-center text-sm text-zinc-500" role="status">{{ t("common.nothingFound") }}</p>
      <p class="border-t border-line px-4 py-2.5 text-xs text-zinc-500">
        {{ t("quickSearch.footer", { mod: modShortcut("Enter") }) }}
      </p>
    </div>
  </div>
</template>
