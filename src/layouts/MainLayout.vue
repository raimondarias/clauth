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
  ChevronDown,
  Folder,
  Tag,
  Star,
  Trash2,
  LayoutGrid,
  X,
  FileUp,
} from "lucide-vue-next";
import Logo from "@/components/Logo.vue";
import ItemEditor from "@/components/ItemEditor.vue";
import ImportModal from "@/components/ImportModal.vue";
import { useVaultStore } from "@/stores/vault";
import { useUiStore } from "@/stores/ui";
import { useSettingsStore } from "@/stores/settings";
import { modShortcut, useShortcuts } from "@/lib/shortcuts";
import type { ItemKind } from "@/lib/types";

const vault = useVaultStore();
const ui = useUiStore();
const settings = useSettingsStore();
const route = useRoute();
const router = useRouter();

useShortcuts();

const newMenuOpen = ref(false);
const newMenuRef = ref<HTMLElement | null>(null);
const mobileNavOpen = ref(false);

const activeItems = computed(() => vault.items.filter((i) => !i.deletedAt));
const trashedItems = computed(() => vault.items.filter((i) => i.deletedAt));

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

function isActive(name: string) {
  return route.name === name;
}

async function onLock() {
  await vault.lock();
  ui.query = "";
  ui.filter = "all";
  await router.replace({ name: "unlock" });
}

function pickPreset(kind: ItemKind) {
  newMenuOpen.value = false;
  ui.openEditor({ item: null, kind });
}

function closeMenuOnOutside(event: PointerEvent) {
  if (!newMenuOpen.value) return;
  const el = newMenuRef.value;
  if (el && !el.contains(event.target as Node)) newMenuOpen.value = false;
}

function closeMenuOnEscape(event: KeyboardEvent) {
  if (event.key === "Escape") {
    newMenuOpen.value = false;
    mobileNavOpen.value = false;
  }
}

onMounted(() => {
  document.addEventListener("pointerdown", closeMenuOnOutside);
  document.addEventListener("keydown", closeMenuOnEscape);
});
onBeforeUnmount(() => {
  document.removeEventListener("pointerdown", closeMenuOnOutside);
  document.removeEventListener("keydown", closeMenuOnEscape);
});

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
    <!-- Demo banner -->
    <div
      v-if="vault.mode === 'demo'"
      class="fixed inset-x-0 top-0 z-40 bg-amber2 px-4 py-1.5 text-center text-xs font-medium text-zinc-950"
    >
      Demo mode. Sample data only, nothing is saved.
    </div>

    <!-- Sidebar (desktop) -->
    <aside class="hidden w-64 shrink-0 flex-col border-r border-line bg-panel md:flex" :class="vault.mode === 'demo' ? 'pt-7' : ''">
      <div class="flex items-center justify-between px-4 pt-5 pb-4">
        <Logo />
        <span v-if="vault.revision" class="rounded-md border border-line bg-panel-2 px-1.5 py-0.5 font-mono text-[10px] text-zinc-500" title="Vault revision">
          r{{ vault.revision }}
        </span>
      </div>

      <nav class="space-y-1 px-3" aria-label="Main">
        <RouterLink to="/vault" class="nav-row" :class="{ 'nav-row-active': isActive('vault') }">
          <VaultIcon class="h-4.5 w-4.5" /> Vault
          <span class="ml-auto text-xs text-zinc-500">{{ activeItems.length }}</span>
        </RouterLink>
        <RouterLink to="/authenticator" class="nav-row" :class="{ 'nav-row-active': isActive('authenticator') }">
          <ShieldCheck class="h-4.5 w-4.5" /> Authenticator
          <span class="ml-auto text-xs text-zinc-500">{{ activeItems.filter((i) => i.hasTotp || i.kind === 'totp').length }}</span>
        </RouterLink>
        <RouterLink to="/generator" class="nav-row" :class="{ 'nav-row-active': isActive('generator') }">
          <KeyRound class="h-4.5 w-4.5" /> Generator
        </RouterLink>
        <RouterLink to="/settings" class="nav-row" :class="{ 'nav-row-active': isActive('settings') }">
          <Settings class="h-4.5 w-4.5" /> Settings
        </RouterLink>
      </nav>

      <div class="mt-6 flex-1 space-y-5 overflow-y-auto px-3 pb-4">
        <div>
          <p class="px-3 pb-1.5 text-[11px] font-semibold tracking-wider text-zinc-600 uppercase">Views</p>
          <div class="space-y-0.5">
            <button class="nav-row w-full" :class="{ 'nav-row-active': ui.filter === 'all' }" @click="ui.filter = 'all'; router.push({ name: 'vault' })">
              <LayoutGrid class="h-4 w-4" /> All items
            </button>
            <button class="nav-row w-full" :class="{ 'nav-row-active': ui.filter === 'favorites' }" @click="ui.filter = 'favorites'; router.push({ name: 'vault' })">
              <Star class="h-4 w-4" /> Favorites
            </button>
            <button class="nav-row w-full" :class="{ 'nav-row-active': ui.filter === 'trash' }" @click="ui.filter = 'trash'; router.push({ name: 'vault' })">
              <Trash2 class="h-4 w-4" /> Trash
              <span v-if="trashedItems.length" class="ml-auto text-xs text-zinc-500">{{ trashedItems.length }}</span>
            </button>
            <button class="nav-row w-full" @click="ui.importOpen = true">
              <FileUp class="h-4 w-4" /> Import
            </button>
          </div>
        </div>

        <div v-if="folders.length">
          <p class="px-3 pb-1.5 text-[11px] font-semibold tracking-wider text-zinc-600 uppercase">Folders</p>
          <div class="space-y-0.5">
            <button
              v-for="f in folders"
              :key="f"
              class="nav-row w-full"
              :class="{ 'nav-row-active': ui.filter === `folder:${f}` }"
              @click="ui.filter = `folder:${f}`; router.push({ name: 'vault' })"
            >
              <Folder class="h-4 w-4 shrink-0" /> <span class="truncate">{{ f }}</span>
            </button>
          </div>
        </div>

        <div v-if="tags.length">
          <p class="px-3 pb-1.5 text-[11px] font-semibold tracking-wider text-zinc-600 uppercase">Tags</p>
          <div class="space-y-0.5">
            <button
              v-for="[tag, count] in tags"
              :key="tag"
              class="nav-row w-full"
              :class="{ 'nav-row-active': ui.filter === `tag:${tag}` }"
              @click="ui.filter = `tag:${tag}`; router.push({ name: 'vault' })"
            >
              <Tag class="h-4 w-4 shrink-0" /> {{ tag }}
              <span class="ml-auto text-xs text-zinc-500">{{ count }}</span>
            </button>
          </div>
        </div>
      </div>

      <div class="border-t border-line p-3">
        <div class="mb-2 flex items-center gap-2 rounded-lg bg-panel-2 px-3 py-2.5">
          <ShieldCheck class="h-4 w-4 shrink-0 text-mint" />
          <p class="text-xs leading-snug text-zinc-400">
            Encrypted on this device
            <span v-if="settings.autoLockMinutes > 0" class="block text-zinc-600">Auto-lock {{ settings.autoLockMinutes }}m</span>
          </p>
        </div>
        <button class="nav-row w-full" @click="onLock">
          <Lock class="h-4.5 w-4.5" /> Lock
        </button>
      </div>
    </aside>

    <!-- Main column -->
    <div class="flex min-w-0 flex-1 flex-col" :class="vault.mode === 'demo' ? 'pt-7' : ''">
      <!-- Top bar -->
      <header class="relative z-40 flex items-center gap-2 border-b border-line bg-panel px-3 py-2.5 sm:gap-3 sm:px-5">
        <button class="icon-btn md:hidden" aria-label="Menu" @click="mobileNavOpen = true">
          <Logo :size="24" :show-wordmark="false" />
        </button>
        <span class="md:hidden"><Logo :size="26" /></span>

        <div class="relative hidden flex-1 sm:block sm:max-w-md">
          <Search class="pointer-events-none absolute top-1/2 left-3 h-4 w-4 -translate-y-1/2 text-zinc-500" />
          <input
            v-model="ui.query"
            type="search"
            placeholder="Search…"
            class="field py-2 pr-14 pl-9"
            @keydown.escape="ui.query = ''"
          />
          <kbd class="pointer-events-none absolute top-1/2 right-3 hidden -translate-y-1/2 rounded border border-line bg-panel-3 px-1.5 py-0.5 text-[10px] text-zinc-500 lg:block">{{ modShortcut("K") }}</kbd>
        </div>

        <div class="ml-auto flex items-center gap-2">
          <div ref="newMenuRef" class="relative">
            <button
              class="btn btn-primary"
              :aria-expanded="newMenuOpen"
              aria-haspopup="menu"
              @click="newMenuOpen = !newMenuOpen"
            >
              <Plus class="h-4 w-4" /> <span class="hidden sm:inline">New item</span>
              <ChevronDown
                class="h-3.5 w-3.5 opacity-70 transition-transform duration-200 ease-out"
                :class="newMenuOpen ? 'rotate-180' : ''"
              />
            </button>
            <Transition name="menu">
              <div v-if="newMenuOpen" class="menu absolute right-0 z-[60] mt-2 w-52 p-1.5" role="menu">
                <button
                  v-for="opt in [
                    { kind: 'login' as ItemKind, label: 'Login', desc: 'Username & password' },
                    { kind: 'totp' as ItemKind, label: '2FA code', desc: 'One-time code' },
                    { kind: 'card' as ItemKind, label: 'Card', desc: 'Payment details' },
                    { kind: 'note' as ItemKind, label: 'Note', desc: 'Private text' },
                  ]"
                  :key="opt.kind"
                  class="menu-item"
                  role="menuitem"
                  @click="pickPreset(opt.kind)"
                >
                  <span class="text-sm text-zinc-100">{{ opt.label }}</span>
                  <span class="text-xs text-zinc-500">{{ opt.desc }}</span>
                </button>
              </div>
            </Transition>
          </div>
          <button class="icon-btn md:hidden" aria-label="Lock" @click="onLock">
            <Lock class="h-5 w-5" />
          </button>
        </div>
      </header>

      <!-- Mobile search -->
      <div class="border-b border-line bg-panel px-3 py-2.5 sm:hidden">
        <div class="relative">
          <Search class="pointer-events-none absolute top-1/2 left-3 h-4 w-4 -translate-y-1/2 text-zinc-500" />
          <input v-model="ui.query" type="search" placeholder="Search…" class="field py-2 pr-3 pl-9" />
        </div>
      </div>

      <main class="min-h-0 flex-1 overflow-hidden">
        <RouterView />
      </main>

      <!-- Mobile bottom nav -->
      <nav class="flex items-stretch justify-around border-t border-line bg-panel pb-[env(safe-area-inset-bottom)] md:hidden" aria-label="Mobile">
        <RouterLink to="/vault" class="flex flex-1 flex-col items-center gap-0.5 py-2.5 text-[11px] transition-colors duration-150" :class="isActive('vault') ? 'text-white' : 'text-zinc-500 hover:text-zinc-200'">
          <VaultIcon class="h-5 w-5" /> Vault
        </RouterLink>
        <RouterLink to="/authenticator" class="flex flex-1 flex-col items-center gap-0.5 py-2.5 text-[11px] transition-colors duration-150" :class="isActive('authenticator') ? 'text-white' : 'text-zinc-500 hover:text-zinc-200'">
          <ShieldCheck class="h-5 w-5" /> 2FA
        </RouterLink>
        <RouterLink to="/generator" class="flex flex-1 flex-col items-center gap-0.5 py-2.5 text-[11px] transition-colors duration-150" :class="isActive('generator') ? 'text-white' : 'text-zinc-500 hover:text-zinc-200'">
          <KeyRound class="h-5 w-5" /> Generate
        </RouterLink>
        <RouterLink to="/settings" class="flex flex-1 flex-col items-center gap-0.5 py-2.5 text-[11px] transition-colors duration-150" :class="isActive('settings') ? 'text-white' : 'text-zinc-500 hover:text-zinc-200'">
          <Settings class="h-5 w-5" /> Settings
        </RouterLink>
      </nav>
    </div>

    <!-- Mobile drawer -->
    <Transition name="drawer">
      <div v-if="mobileNavOpen" class="fixed inset-0 z-50 bg-black/60 backdrop-blur-[2px] md:hidden" @click.self="mobileNavOpen = false">
        <div class="drawer-panel anim-drawer flex h-full w-72 flex-col bg-panel p-4 shadow-pop">
          <div class="mb-4 flex items-center justify-between">
            <Logo />
            <button class="icon-btn" aria-label="Close" @click="mobileNavOpen = false"><X class="h-5 w-5" /></button>
          </div>
          <div class="min-h-0 flex-1 space-y-1 overflow-y-auto">
            <button class="nav-row w-full" @click="ui.filter = 'all'; mobileNavOpen = false; router.push({ name: 'vault' })"><LayoutGrid class="h-4 w-4" /> All items</button>
            <button class="nav-row w-full" @click="ui.filter = 'favorites'; mobileNavOpen = false; router.push({ name: 'vault' })"><Star class="h-4 w-4" /> Favorites</button>
            <button v-if="folders.length" v-for="f in folders" :key="f" class="nav-row w-full" @click="ui.filter = `folder:${f}`; mobileNavOpen = false; router.push({ name: 'vault' })"><Folder class="h-4 w-4 shrink-0" /> <span class="truncate">{{ f }}</span></button>
            <button class="nav-row w-full" @click="ui.filter = 'trash'; mobileNavOpen = false; router.push({ name: 'vault' })"><Trash2 class="h-4 w-4" /> Trash</button>
            <template v-if="tags.length">
              <p class="px-3 pt-4 pb-1.5 text-[11px] font-semibold tracking-wider text-zinc-600 uppercase">Tags</p>
              <button
                v-for="[tag, count] in tags"
                :key="tag"
                class="nav-row w-full"
                :class="{ 'nav-row-active': ui.filter === `tag:${tag}` }"
                @click="ui.filter = `tag:${tag}`; mobileNavOpen = false; router.push({ name: 'vault' })"
              >
                <Tag class="h-4 w-4 shrink-0" /> <span class="truncate">{{ tag }}</span>
                <span class="ml-auto text-xs text-zinc-500">{{ count }}</span>
              </button>
            </template>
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
