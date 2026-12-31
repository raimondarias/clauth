<script setup lang="ts">
import { computed, ref } from "vue";
import { useI18n } from "vue-i18n";
import { LayoutGrid, Pencil, Plus, Star, Tag, Trash2 } from "lucide-vue-next";
import GroupIcon from "./GroupIcon.vue";
import { useVaultStore } from "@/stores/vault";
import { useUiStore } from "@/stores/ui";
import { formatNumber } from "@/lib/i18n";

/** Filter list shared by the desktop sidebar and the mobile drawer. */
const props = defineProps<{ activeClass: string; showActive: boolean; rowClass?: string }>();
const emit = defineEmits<{ select: [value: string]; edit: [name: string | null] }>();

const vault = useVaultStore();
const ui = useUiStore();
const { t } = useI18n();

/** Drag type of a vault list item; carries only its id. */
const ITEM_TYPE = "application/x-clauth-item";

const activeItems = computed(() => vault.items.filter((i) => !i.deletedAt));
const trashCount = computed(() => vault.items.length - activeItems.value.length);
const groupCounts = computed(() => {
  const map = new Map<string, number>();
  for (const i of activeItems.value) if (i.folder) map.set(i.folder, (map.get(i.folder) ?? 0) + 1);
  return map;
});
const tags = computed(() => {
  const map = new Map<string, number>();
  for (const i of activeItems.value) for (const t of i.tags) map.set(t, (map.get(t) ?? 0) + 1);
  return [...map.entries()].sort((a, b) => b[1] - a[1]).slice(0, 12);
});

const main = computed(() => [
  { value: "all", label: t("sidebar.allItems"), icon: LayoutGrid, count: 0 },
  { value: "favorites", label: t("sidebar.favorites"), icon: Star, count: 0 },
]);
const rest = computed(() => [
  ...tags.value.map(([t, count]) => ({ value: `tag:${t}`, label: t, icon: Tag, count })),
  { value: "trash", label: t("sidebar.trash"), icon: Trash2, count: trashCount.value },
]);

function classes(value: string) {
  return [props.rowClass, props.showActive && ui.filter === value ? props.activeClass : ""];
}

const dropTarget = ref<string | null>(null);

function onDragOver(event: DragEvent, name: string) {
  if (!event.dataTransfer?.types.includes(ITEM_TYPE)) return;
  event.preventDefault();
  event.dataTransfer.dropEffect = "move";
  dropTarget.value = name;
}

function onDragLeave(event: DragEvent) {
  const row = event.currentTarget as HTMLElement;
  if (!row.contains(event.relatedTarget as Node | null)) dropTarget.value = null;
}

async function onDrop(event: DragEvent, name: string) {
  dropTarget.value = null;
  const id = event.dataTransfer?.getData(ITEM_TYPE);
  if (!id) return;
  event.preventDefault();
  try {
    await vault.moveToGroup(id, name);
  } catch {
    /* already reported by the store */
  }
}
</script>

<template>
  <button v-for="f in main" :key="f.value" type="button" class="nav-row w-full" :class="classes(f.value)" @click="emit('select', f.value)">
    <component :is="f.icon" class="h-4 w-4 shrink-0" />
    <span class="truncate">{{ f.label }}</span>
  </button>

  <div role="group" :aria-label="t('sidebar.groups')" class="py-2">
    <div class="flex items-center justify-between ps-3">
      <span class="text-[13px] font-medium text-zinc-500">{{ t("sidebar.groups") }}</span>
      <button type="button" class="icon-btn h-7 w-7" :aria-label="t('sidebar.newGroup')" :title="t('sidebar.newGroup')" @click="emit('edit', null)">
        <Plus class="h-4 w-4" />
      </button>
    </div>
    <div
      v-for="g in vault.groups"
      :key="g.name"
      class="group flex items-center gap-0.5 rounded-xl"
      :class="dropTarget === g.name ? 'bg-accent-soft ring-1 ring-accent ring-inset' : ''"
      @dragover="onDragOver($event, g.name)"
      @dragleave="onDragLeave"
      @drop="onDrop($event, g.name)"
    >
      <button type="button" class="nav-row min-w-0 flex-1" :class="classes(`group:${g.name}`)" @click="emit('select', `group:${g.name}`)">
        <GroupIcon :name="g.name" class="h-4 w-4" />
        <span class="truncate" dir="auto">{{ g.name }}</span>
        <span v-if="groupCounts.get(g.name)" class="ms-auto text-xs text-zinc-600">{{ formatNumber(groupCounts.get(g.name)!) }}</span>
      </button>
      <button
        type="button"
        class="icon-btn h-7 w-7 [@media(hover:hover)]:opacity-0 [@media(hover:hover)]:group-hover:opacity-100 [@media(hover:hover)]:focus-visible:opacity-100"
        :aria-label="t('sidebar.editGroupNamed', { name: g.name })"
        :title="t('sidebar.editGroup')"
        @click="emit('edit', g.name)"
      >
        <Pencil class="h-3.5 w-3.5" />
      </button>
    </div>
    <p v-if="!vault.groups.length" class="px-3 py-1 text-xs text-zinc-600">{{ t("sidebar.noGroups") }}</p>
  </div>

  <button v-for="f in rest" :key="f.value" type="button" class="nav-row w-full" :class="classes(f.value)" @click="emit('select', f.value)">
    <component :is="f.icon" class="h-4 w-4 shrink-0" />
    <span class="truncate" dir="auto">{{ f.label }}</span>
    <span v-if="f.count" class="ms-auto text-xs text-zinc-600">{{ formatNumber(f.count) }}</span>
  </button>
</template>
