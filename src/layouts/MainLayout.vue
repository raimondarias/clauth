<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { useRoute, useRouter } from "vue-router";
import {
  Vault as VaultIcon,
  ShieldCheck,
  KeyRound,
  Settings,
  Lock,
  Search,
  Plus,
  Folder,
  Tag,
  Star,
  Trash2,
  LayoutGrid,
  Menu,
  X,
} from "lucide-vue-next";
import Logo from "@/components/Logo.vue";
import ItemEditor from "@/components/ItemEditor.vue";
import ImportModal from "@/components/ImportModal.vue";
import { useVaultStore } from "@/stores/vault";
import { useUiStore } from "@/stores/ui";
import { modShortcut, useShortcuts } from "@/lib/shortcuts";

const vault = useVaultStore();
const ui = useUiStore();
const route = useRoute();
const router = useRouter();

useShortcuts();

const mobileNavOpen = ref(false);

const activeItems = computed(() => vault.items.filter((i) => !i.deletedAt));
const trashCount = computed(() => vault.items.length - activeItems.value.length);

const folders = computed(() => {
  const set = new Set<string>();
  for (const i of activeItems.value) if (i.folder) set.add(i.folder);
  return [...set].sort();
});
const tags = computed(() => {
  const map = new Map<string, number>();
  for (const i of activeItems.value) for (const t of i.tags) map.set(t, (map.get(t) ?? 0) + 1);
  return [...map.entries()].sort((a, b) => b[1] - a[1]).slice(0, 12);
});

const pages = [
  { name: "vault", label: "Vault", short: "Vault", icon: VaultIcon },
  { name: "authenticator", label: "2FA codes", short: "2FA", icon: ShieldCheck },
  { name: "generator", label: "Generator", short: "Generate", icon: KeyRound },
  { name: "settings", label: "Settings", short: "Settings", icon: Settings },
];

const filters = computed(() => [
  { value: "all", label: "All items", icon: LayoutGrid, count: 0 },
  { value: "favorites", label: "Favorites", icon: Star, count: 0 },
  ...folders.value.map((f) => ({ value: `folder:${f}`, label: f, icon: Folder, count: 0 })),
  ...tags.value.map(([t, count]) => ({ value: `tag:${t}`, label: t, icon: Tag, count })),
  { value: "trash", label: "Trash", icon: Trash2, count: trashCount.value },
]);

function showFilter(value: string) {
  ui.filter = value;
  mobileNavOpen.value = false;
  void router.push({ name: "vault" });
}

async function onLock() {
  await vault.lock();
  ui.query = "";
  ui.filter = "all";
  await router.replace({ name: "unlock" });
}

function closeDrawerOnEscape(event: KeyboardEvent) {
  if (event.key === "Escape") mobileNavOpen.value = false;
}

onMounted(() => document.addEventListener("keydown", closeDrawerOnEscape));
onBeforeUnmount(() => document.removeEventListener("keydown", closeDrawerOnEscape));

watch(
  () => vault.unlocked,
  async (unlocked) => {
    if (!unlocked && route.name !== "unlock") {
      await router.replace({ name: "unlock" });
    }
  },
);
</script>

<template>
  <div class="flex h-dvh overflow-hidden bg-ink text-zinc-100">
    <div
      v-if="vault.mode === 'demo'"
      class="fixed inset-x-0 top-0 z-40 flex h-6 items-center justify-center bg-amber2 px-4 text-[11px] font-medium text-zinc-950"
    >
      Demo mode. Sample data only, nothing is saved.
    </div>

    <!-- Sidebar (desktop) -->
    <aside class="hidden w-60 shrink-0 flex-col border-r border-line px-3 pb-3 md:flex" :class="vault.mode === 'demo' ? 'pt-6' : ''">
      <div class="px-3 pt-5 pb-6">
        <Logo />
      </div>

      <nav class="space-y-1" aria-label="Main">
        <RouterLink v-for="p in pages" :key="p.name" :to="{ name: p.name }" class="nav-row" :class="{ 'nav-row-active': route.name === p.name }">
          <component :is="p.icon" class="h-4.5 w-4.5" /> {{ p.label }}
        </RouterLink>
      </nav>

      <div class="mt-6 min-h-0 flex-1 space-y-0.5 overflow-y-auto border-t border-line pt-4">
        <button
          v-for="f in filters"
          :key="f.value"
          class="nav-row w-full py-2"
          :class="{ 'bg-panel-2 text-zinc-50': route.name === 'vault' && ui.filter === f.value }"
          @click="showFilter(f.value)"
        >
          <component :is="f.icon" class="h-4 w-4 shrink-0" />
          <span class="truncate">{{ f.label }}</span>
          <span v-if="f.count" class="ml-auto text-xs text-zinc-600">{{ f.count }}</span>
        </button>
      </div>

      <button class="nav-row w-full" @click="onLock">
        <Lock class="h-4.5 w-4.5" /> Lock
      </button>
    </aside>

    <!-- Main column -->
    <div class="flex min-w-0 flex-1 flex-col" :class="vault.mode === 'demo' ? 'pt-6' : ''">
      <header class="flex items-center gap-2 px-3 py-3 sm:gap-3 sm:px-5">
        <button class="icon-btn md:hidden" aria-label="Menu" @click="mobileNavOpen = true">
          <Menu class="h-5 w-5" />
        </button>

        <div class="relative min-w-0 flex-1 sm:max-w-md">
          <Search class="pointer-events-none absolute top-1/2 left-3.5 h-4 w-4 -translate-y-1/2 text-zinc-500" />
          <input
            v-model="ui.query"
            type="search"
            placeholder="Search"
            aria-label="Search"
            class="field py-2.5 pr-3 pl-10 text-sm lg:pr-14"
            @keydown.escape="ui.query = ''"
          />
          <kbd class="pointer-events-none absolute top-1/2 right-3 hidden -translate-y-1/2 rounded-md bg-panel-3 px-1.5 py-0.5 text-[10px] text-zinc-500 lg:block">{{ modShortcut("K") }}</kbd>
        </div>

        <button class="btn btn-primary ml-auto px-3 sm:px-4" aria-label="New" @click="ui.openEditor({ item: null })">
          <Plus class="h-4.5 w-4.5" /> <span class="hidden sm:inline">New</span>
        </button>
        <button class="icon-btn md:hidden" aria-label="Lock" @click="onLock">
          <Lock class="h-5 w-5" />
        </button>
      </header>

      <main class="relative min-h-0 flex-1 overflow-hidden">
        <RouterView v-slot="{ Component }">
          <Transition name="page" mode="out-in">
            <component :is="Component" />
          </Transition>
        </RouterView>
      </main>

      <!-- Mobile bottom nav -->
      <nav class="flex border-t border-line bg-panel pb-[env(safe-area-inset-bottom)] md:hidden" aria-label="Mobile">
        <RouterLink
          v-for="p in pages"
          :key="p.name"
          :to="{ name: p.name }"
          class="flex flex-1 flex-col items-center gap-1 py-2.5 text-[11px] transition-colors duration-150"
          :class="route.name === p.name ? 'font-medium text-accent-2' : 'text-zinc-500 hover:text-zinc-200'"
        >
          <component :is="p.icon" class="h-5 w-5" /> {{ p.short }}
        </RouterLink>
      </nav>
    </div>

    <!-- Mobile drawer -->
    <Transition name="drawer">
      <div v-if="mobileNavOpen" class="fixed inset-0 z-50 bg-black/65 backdrop-blur-sm md:hidden" @click.self="mobileNavOpen = false">
        <div class="drawer-panel flex h-full w-72 max-w-[85vw] flex-col bg-panel p-4 shadow-pop">
          <div class="mb-4 flex items-center justify-between">
            <Logo />
            <button class="icon-btn" aria-label="Close" @click="mobileNavOpen = false"><X class="h-5 w-5" /></button>
          </div>
          <div class="min-h-0 flex-1 space-y-1 overflow-y-auto">
            <button
              v-for="f in filters"
              :key="f.value"
              class="nav-row w-full"
              :class="{ 'nav-row-active': ui.filter === f.value }"
              @click="showFilter(f.value)"
            >
              <component :is="f.icon" class="h-4 w-4 shrink-0" />
              <span class="truncate">{{ f.label }}</span>
              <span v-if="f.count" class="ml-auto text-xs text-zinc-500">{{ f.count }}</span>
            </button>
          </div>
          <button class="nav-row mt-2 w-full" @click="onLock">
            <Lock class="h-4 w-4" /> Lock
          </button>
        </div>
      </div>
    </Transition>

    <ImportModal v-if="ui.importOpen" @close="ui.importOpen = false" />

    <!-- Global item editor -->
    <ItemEditor
      v-if="ui.editor"
      :key="ui.editor.key"
      :item="ui.editor.item"
      :preset-kind="ui.editor.kind"
      :prefill-password="ui.editor.prefillPassword"
      :prefill-title="ui.editor.prefillTitle"
      @cancel="ui.closeEditor"
      @saved="ui.closeEditor"
    />
  </div>
</template>
