<script setup lang="ts">
import { computed, ref, watch } from "vue";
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
} from "lucide-vue-next";
import Logo from "@/components/Logo.vue";
import ItemEditor from "@/components/ItemEditor.vue";
import { useVaultStore } from "@/stores/vault";
import { useUiStore } from "@/stores/ui";
import { useSettingsStore } from "@/stores/settings";
import type { ItemKind } from "@/lib/types";

const vault = useVaultStore();
const ui = useUiStore();
const settings = useSettingsStore();
const route = useRoute();
const router = useRouter();

const newMenuOpen = ref(false);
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

const navClass = (active: boolean) =>
  active
    ? "flex items-center gap-2.5 rounded-lg bg-accent-soft px-3 py-2 text-sm font-medium text-white"
    : "flex items-center gap-2.5 rounded-lg px-3 py-2 text-sm text-zinc-400 transition hover:bg-panel-3 hover:text-zinc-100";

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
      Browser demo — sample data in memory only, nothing is encrypted or saved. Use the desktop app for the real vault.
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
        <RouterLink to="/vault" :class="navClass(isActive('vault'))">
          <VaultIcon class="h-4.5 w-4.5" /> Vault
          <span class="ml-auto text-xs text-zinc-500">{{ activeItems.length }}</span>
        </RouterLink>
        <RouterLink to="/authenticator" :class="navClass(isActive('authenticator'))">
          <ShieldCheck class="h-4.5 w-4.5" /> Authenticator
          <span class="ml-auto text-xs text-zinc-500">{{ activeItems.filter((i) => i.hasTotp || i.kind === 'totp').length }}</span>
        </RouterLink>
        <RouterLink to="/generator" :class="navClass(isActive('generator'))">
          <KeyRound class="h-4.5 w-4.5" /> Generator
        </RouterLink>
        <RouterLink to="/settings" :class="navClass(isActive('settings'))">
          <Settings class="h-4.5 w-4.5" /> Settings
        </RouterLink>
      </nav>

      <div class="mt-6 flex-1 space-y-5 overflow-y-auto px-3 pb-4">
        <div>
          <p class="px-3 pb-1.5 text-[11px] font-semibold tracking-wider text-zinc-600 uppercase">Views</p>
          <div class="space-y-0.5">
            <button class="flex w-full items-center gap-2.5 rounded-lg px-3 py-1.5 text-sm" :class="ui.filter === 'all' ? 'bg-panel-3 text-zinc-50' : 'text-zinc-400 hover:bg-panel-3 hover:text-zinc-100'" @click="ui.filter = 'all'; router.push({ name: 'vault' })">
              <LayoutGrid class="h-4 w-4" /> All items
            </button>
            <button class="flex w-full items-center gap-2.5 rounded-lg px-3 py-1.5 text-sm" :class="ui.filter === 'favorites' ? 'bg-panel-3 text-zinc-50' : 'text-zinc-400 hover:bg-panel-3 hover:text-zinc-100'" @click="ui.filter = 'favorites'; router.push({ name: 'vault' })">
              <Star class="h-4 w-4" /> Favorites
            </button>
            <button class="flex w-full items-center gap-2.5 rounded-lg px-3 py-1.5 text-sm" :class="ui.filter === 'trash' ? 'bg-panel-3 text-zinc-50' : 'text-zinc-400 hover:bg-panel-3 hover:text-zinc-100'" @click="ui.filter = 'trash'; router.push({ name: 'vault' })">
              <Trash2 class="h-4 w-4" /> Trash
              <span v-if="trashedItems.length" class="ml-auto text-xs text-zinc-500">{{ trashedItems.length }}</span>
            </button>
          </div>
        </div>

        <div v-if="folders.length">
          <p class="px-3 pb-1.5 text-[11px] font-semibold tracking-wider text-zinc-600 uppercase">Folders</p>
          <div class="space-y-0.5">
            <button
              v-for="f in folders"
              :key="f"
              class="flex w-full items-center gap-2.5 rounded-lg px-3 py-1.5 text-sm"
              :class="ui.filter === `folder:${f}` ? 'bg-panel-3 text-zinc-50' : 'text-zinc-400 hover:bg-panel-3 hover:text-zinc-100'"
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
              class="flex w-full items-center gap-2.5 rounded-lg px-3 py-1.5 text-sm"
              :class="ui.filter === `tag:${tag}` ? 'bg-panel-3 text-zinc-50' : 'text-zinc-400 hover:bg-panel-3 hover:text-zinc-100'"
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
            Vault encrypted locally
            <span v-if="settings.autoLockMinutes > 0" class="block text-zinc-600">Auto-lock: {{ settings.autoLockMinutes }}m idle</span>
          </p>
        </div>
        <button class="flex w-full items-center gap-2.5 rounded-lg px-3 py-2 text-sm text-zinc-300 transition hover:bg-panel-3" @click="onLock">
          <Lock class="h-4.5 w-4.5" /> Lock vault
        </button>
      </div>
    </aside>

    <!-- Main column -->
    <div class="flex min-w-0 flex-1 flex-col" :class="vault.mode === 'demo' ? 'pt-7' : ''">
      <!-- Top bar -->
      <header class="flex items-center gap-2 border-b border-line bg-panel/80 px-3 py-2.5 backdrop-blur sm:gap-3 sm:px-5">
        <button class="rounded-lg p-2 text-zinc-300 hover:bg-panel-3 md:hidden" aria-label="Menu" @click="mobileNavOpen = true">
          <Logo :size="24" :show-wordmark="false" />
        </button>
        <span class="md:hidden"><Logo :size="26" /></span>

        <div class="relative hidden flex-1 sm:block sm:max-w-md">
          <Search class="pointer-events-none absolute top-1/2 left-3 h-4 w-4 -translate-y-1/2 text-zinc-500" />
          <input
            ref="ui.searchInputEl"
            v-model="ui.query"
            type="search"
            placeholder="Search vault…"
            class="w-full rounded-lg border border-line bg-panel-2 py-2 pr-14 pl-9 text-sm text-zinc-100 placeholder:text-zinc-600 focus:border-accent focus:outline-none"
            @keydown.escape="ui.query = ''"
          />
          <kbd class="pointer-events-none absolute top-1/2 right-3 hidden -translate-y-1/2 rounded border border-line bg-panel-3 px-1.5 py-0.5 text-[10px] text-zinc-500 lg:block">Ctrl K</kbd>
        </div>

        <div class="ml-auto flex items-center gap-2">
          <div class="relative">
            <button
              class="flex items-center gap-1.5 rounded-lg bg-accent px-3.5 py-2 text-sm font-medium text-white shadow hover:bg-accent-2"
              @click="newMenuOpen = !newMenuOpen"
            >
              <Plus class="h-4 w-4" /> <span class="hidden sm:inline">New item</span>
              <ChevronDown class="h-3.5 w-3.5 opacity-70" />
            </button>
            <div v-if="newMenuOpen" class="anim-pop absolute right-0 z-40 mt-2 w-52 overflow-hidden rounded-xl border border-line-2 bg-panel-2 shadow-2xl shadow-black/50">
              <button v-for="opt in [
                { kind: 'login' as ItemKind, label: 'Login', desc: 'Username & password' },
                { kind: 'totp' as ItemKind, label: 'Authenticator', desc: 'TOTP two-factor code' },
                { kind: 'card' as ItemKind, label: 'Card', desc: 'Payment card details' },
                { kind: 'note' as ItemKind, label: 'Secure note', desc: 'Encrypted free text' },
              ]" :key="opt.kind" class="flex w-full flex-col px-4 py-2.5 text-left hover:bg-panel-3" @click="pickPreset(opt.kind)">
                <span class="text-sm text-zinc-100">{{ opt.label }}</span>
                <span class="text-xs text-zinc-500">{{ opt.desc }}</span>
              </button>
            </div>
          </div>
          <button class="rounded-lg p-2 text-zinc-400 hover:bg-panel-3 hover:text-zinc-100 md:hidden" aria-label="Lock vault" @click="onLock">
            <Lock class="h-5 w-5" />
          </button>
        </div>
      </header>

      <!-- Mobile search -->
      <div class="border-b border-line bg-panel px-3 py-2.5 sm:hidden">
        <div class="relative">
          <Search class="pointer-events-none absolute top-1/2 left-3 h-4 w-4 -translate-y-1/2 text-zinc-500" />
          <input v-model="ui.query" type="search" placeholder="Search vault…" class="w-full rounded-lg border border-line bg-panel-2 py-2 pr-3 pl-9 text-sm text-zinc-100 placeholder:text-zinc-600 focus:border-accent focus:outline-none" />
        </div>
      </div>

      <main class="min-h-0 flex-1 overflow-hidden">
        <RouterView />
      </main>

      <!-- Mobile bottom nav -->
      <nav class="flex items-stretch justify-around border-t border-line bg-panel pb-[env(safe-area-inset-bottom)] md:hidden" aria-label="Mobile">
        <RouterLink to="/vault" class="flex flex-1 flex-col items-center gap-0.5 py-2.5 text-[11px]" :class="isActive('vault') ? 'text-white' : 'text-zinc-500'">
          <VaultIcon class="h-5 w-5" /> Vault
        </RouterLink>
        <RouterLink to="/authenticator" class="flex flex-1 flex-col items-center gap-0.5 py-2.5 text-[11px]" :class="isActive('authenticator') ? 'text-white' : 'text-zinc-500'">
          <ShieldCheck class="h-5 w-5" /> 2FA
        </RouterLink>
        <RouterLink to="/generator" class="flex flex-1 flex-col items-center gap-0.5 py-2.5 text-[11px]" :class="isActive('generator') ? 'text-white' : 'text-zinc-500'">
          <KeyRound class="h-5 w-5" /> Generate
        </RouterLink>
        <RouterLink to="/settings" class="flex flex-1 flex-col items-center gap-0.5 py-2.5 text-[11px]" :class="isActive('settings') ? 'text-white' : 'text-zinc-500'">
          <Settings class="h-5 w-5" /> Settings
        </RouterLink>
      </nav>
    </div>

    <!-- Mobile drawer -->
    <div v-if="mobileNavOpen" class="fixed inset-0 z-50 bg-black/60 md:hidden" @click.self="mobileNavOpen = false">
      <div class="anim-pop flex h-full w-72 flex-col bg-panel p-4">
        <div class="mb-4 flex items-center justify-between">
          <Logo />
          <button class="rounded-lg p-1.5 text-zinc-400 hover:bg-panel-3" aria-label="Close menu" @click="mobileNavOpen = false"><X class="h-5 w-5" /></button>
        </div>
        <div class="space-y-1">
          <button class="flex w-full items-center gap-2.5 rounded-lg px-3 py-2 text-sm text-zinc-300 hover:bg-panel-3" @click="ui.filter = 'all'; mobileNavOpen = false; router.push({ name: 'vault' })"><LayoutGrid class="h-4 w-4" /> All items</button>
          <button class="flex w-full items-center gap-2.5 rounded-lg px-3 py-2 text-sm text-zinc-300 hover:bg-panel-3" @click="ui.filter = 'favorites'; mobileNavOpen = false; router.push({ name: 'vault' })"><Star class="h-4 w-4" /> Favorites</button>
          <button v-if="folders.length" v-for="f in folders" :key="f" class="flex w-full items-center gap-2.5 rounded-lg px-3 py-2 text-sm text-zinc-300 hover:bg-panel-3" @click="ui.filter = `folder:${f}`; mobileNavOpen = false; router.push({ name: 'vault' })"><Folder class="h-4 w-4" /> {{ f }}</button>
          <button class="flex w-full items-center gap-2.5 rounded-lg px-3 py-2 text-sm text-zinc-300 hover:bg-panel-3" @click="ui.filter = 'trash'; mobileNavOpen = false; router.push({ name: 'vault' })"><Trash2 class="h-4 w-4" /> Trash</button>
        </div>
        <button class="mt-auto flex w-full items-center gap-2.5 rounded-lg px-3 py-2 text-sm text-zinc-300 hover:bg-panel-3" @click="onLock">
          <Lock class="h-4 w-4" /> Lock vault
        </button>
      </div>
    </div>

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
