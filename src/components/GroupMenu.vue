<script setup lang="ts">
import { nextTick, onBeforeUnmount, ref } from "vue";
import { Check, ChevronDown, FolderMinus, FolderPlus, Plus } from "lucide-vue-next";
import GroupIcon from "./GroupIcon.vue";
import { useVaultStore } from "@/stores/vault";
import { useUiStore } from "@/stores/ui";
import { useI18n } from "vue-i18n";
import type { VaultItem } from "@/lib/types";

/** "Group" chip of an item, with a menu to move it. */
const props = defineProps<{ item: VaultItem }>();
const vault = useVaultStore();
const ui = useUiStore();
const { t } = useI18n();

const open = ref(false);
const root = ref<HTMLElement | null>(null);
const trigger = ref<HTMLButtonElement | null>(null);

function entries(): HTMLElement[] {
  return [...(root.value?.querySelectorAll<HTMLElement>('[role^="menuitem"]') ?? [])];
}

function onOutside(event: PointerEvent) {
  if (!root.value?.contains(event.target as Node)) close(false);
}

async function show() {
  open.value = true;
  document.addEventListener("pointerdown", onOutside);
  await nextTick();
  const list = entries();
  (list.find((el) => el.getAttribute("aria-checked") === "true") ?? list[0])?.focus();
}

function close(refocus = true) {
  open.value = false;
  document.removeEventListener("pointerdown", onOutside);
  if (refocus) trigger.value?.focus();
}

onBeforeUnmount(() => document.removeEventListener("pointerdown", onOutside));

function onKeydown(event: KeyboardEvent) {
  if (!open.value) return;
  if (event.key === "Escape") {
    event.preventDefault();
    close();
  } else if (event.key === "Tab") {
    close(false);
  } else if (["ArrowDown", "ArrowUp", "Home", "End"].includes(event.key)) {
    event.preventDefault();
    const list = entries();
    const index = list.indexOf(document.activeElement as HTMLElement);
    const next =
      event.key === "Home" ? 0
      : event.key === "End" ? list.length - 1
      : (index + (event.key === "ArrowDown" ? 1 : -1) + list.length) % list.length;
    list[next]?.focus();
  }
}

async function move(name: string | undefined) {
  close();
  try {
    await vault.moveToGroup(props.item.id, name);
  } catch {
    /* already reported by the store */
  }
}

function newGroup() {
  const id = props.item.id;
  // Focus the chip first so the dialog returns focus to it.
  close();
  ui.openGroupEditor({ name: null, onSaved: (name) => void vault.moveToGroup(id, name).catch(() => {}) });
}
</script>

<template>
  <div ref="root" class="relative max-w-full" @keydown="onKeydown">
    <button
      ref="trigger"
      type="button"
      class="flex max-w-full cursor-pointer items-center gap-1.5 rounded-lg bg-panel-2 px-2.5 py-1 text-xs text-zinc-300 transition-colors hover:bg-panel-3 hover:text-zinc-50"
      aria-haspopup="menu"
      :aria-expanded="open"
      @click="open ? close() : show()"
    >
      <GroupIcon v-if="item.folder" :name="item.folder" class="h-3.5 w-3.5" />
      <FolderPlus v-else class="h-3.5 w-3.5 shrink-0 text-zinc-500" />
      <span class="truncate" dir="auto">{{ item.folder || t("groupMenu.group") }}</span>
      <ChevronDown class="h-3 w-3 shrink-0 text-zinc-500" />
    </button>

    <div v-if="open" role="menu" :aria-label="t('groupMenu.moveToGroup')" class="anim-fade absolute top-full start-0 z-30 mt-1.5 max-h-64 w-56 overflow-y-auto rounded-xl bg-panel-2 p-1 shadow-pop">
      <button
        v-for="g in vault.groups"
        :key="g.name"
        type="button"
        role="menuitemradio"
        :aria-checked="item.folder === g.name"
        class="nav-row w-full py-2 text-zinc-200 hover:bg-panel-3"
        @click="move(g.name)"
      >
        <GroupIcon :name="g.name" class="h-4 w-4" />
        <span class="truncate" dir="auto">{{ g.name }}</span>
        <Check v-if="item.folder === g.name" class="ms-auto h-4 w-4 shrink-0 text-accent-2" />
      </button>
      <button type="button" role="menuitemradio" :aria-checked="!item.folder" class="nav-row w-full py-2 hover:bg-panel-3" @click="move(undefined)">
        <FolderMinus class="h-4 w-4 shrink-0" /> {{ t("groupMenu.none") }}
        <Check v-if="!item.folder" class="ms-auto h-4 w-4 shrink-0 text-accent-2" />
      </button>
      <button type="button" role="menuitem" class="nav-row w-full py-2 text-accent-2 hover:bg-panel-3" @click="newGroup">
        <Plus class="h-4 w-4 shrink-0" /> {{ t("groupMenu.newGroup") }}
      </button>
    </div>
  </div>
</template>
