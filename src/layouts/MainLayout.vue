<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from "vue";
import { useRoute, useRouter } from "vue-router";
import { useI18n } from "vue-i18n";
import {
  Vault as VaultIcon,
  ShieldCheck,
  KeyRound,
  Settings,
  Lock,
  Search,
  Plus,
  Menu,
  X,
  HeartPulse,
} from "lucide-vue-next";
import Logo from "@/components/Logo.vue";
import ItemEditor from "@/components/ItemEditor.vue";
import ImportModal from "@/components/ImportModal.vue";
import GroupEditor from "@/components/GroupEditor.vue";
import SidebarFilters from "@/components/SidebarFilters.vue";
import QuickSearch from "@/components/QuickSearch.vue";
import { useVaultStore } from "@/stores/vault";
import { useUiStore } from "@/stores/ui";
import { modShortcut, useShortcuts } from "@/lib/shortcuts";

const vault = useVaultStore();
const ui = useUiStore();
const route = useRoute();
const router = useRouter();
const { t } = useI18n();

useShortcuts();

const mobileNavOpen = ref(false);

const pages = [
  { name: "vault", labelKey: "nav.vault", shortKey: "nav.vaultShort", icon: VaultIcon },
  { name: "authenticator", labelKey: "nav.authenticator", shortKey: "nav.authenticatorShort", icon: ShieldCheck },
  { name: "generator", labelKey: "nav.generator", shortKey: "nav.generatorShort", icon: KeyRound },
  { name: "settings", labelKey: "nav.settings", shortKey: "nav.settingsShort", icon: Settings },
];

// The bottom bar keeps four items; on phones Health is in the drawer and Settings.
const health = { name: "health", labelKey: "nav.health", shortKey: "nav.healthShort", icon: HeartPulse };
// Settings sits at the bottom of the sidebar, next to the lock button.
const sidebarPages = [...pages.slice(0, -1), health];

function showFilter(value: string) {
  ui.filter = value;
  mobileNavOpen.value = false;
  void router.push({ name: "vault" });
}

/** "Vault" means everything: a filter like Trash must not stick to it. */
function onPage(name: string) {
  if (name === "vault") ui.filter = "all";
}

function editGroup(name: string | null) {
  mobileNavOpen.value = false;
  ui.openGroupEditor({ name });
}

function onGroupSaved(name: string) {
  const request = ui.groupEditor;
  ui.closeGroupEditor();
  request?.onSaved?.(name);
}

// A group can vanish (deleted, or an imported one that lost its last item).
watch(
  () => vault.groups.map((g) => g.name),
  (names) => {
    if (ui.filter.startsWith("group:") && !names.includes(ui.filter.slice("group:".length))) ui.filter = "all";
  },
);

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
      {{ t("nav.demoBanner") }}
    </div>

    <!-- Sidebar (desktop) -->
    <aside class="hidden w-60 shrink-0 flex-col border-e border-line px-3 pb-3 md:flex" :class="vault.mode === 'demo' ? 'pt-6' : ''">
      <div class="px-3 pt-5 pb-6">
        <Logo />
      </div>

      <nav class="space-y-1" :aria-label="t('nav.main')">
        <RouterLink v-for="p in sidebarPages" :key="p.name" :to="{ name: p.name }" class="nav-row" :class="{ 'nav-row-active': route.name === p.name }" @click="onPage(p.name)">
          <component :is="p.icon" class="h-4.5 w-4.5" /> {{ t(p.labelKey) }}
        </RouterLink>
      </nav>

      <div class="mt-6 min-h-0 flex-1 space-y-0.5 overflow-y-auto border-t border-line pt-4">
        <SidebarFilters
          row-class="py-2"
          active-class="bg-panel-2 text-zinc-50"
          :show-active="route.name === 'vault'"
          @select="showFilter"
          @edit="editGroup"
        />
      </div>

      <div class="flex items-center gap-1.5 pt-2">
        <RouterLink :to="{ name: 'settings' }" class="nav-row min-w-0 flex-1" :class="{ 'nav-row-active': route.name === 'settings' }">
          <Settings class="h-4.5 w-4.5" /> {{ t("nav.settings") }}
        </RouterLink>
        <button type="button" class="icon-btn h-10 w-10" :aria-label="t('nav.lock')" :title="t('nav.lock')" @click="onLock">
          <Lock class="h-4.5 w-4.5" />
        </button>
      </div>
    </aside>

    <!-- Main column -->
    <div class="flex min-w-0 flex-1 flex-col" :class="vault.mode === 'demo' ? 'pt-6' : ''">
      <header class="flex items-center gap-2 px-3 py-3 sm:gap-3 sm:px-5">
        <button class="icon-btn md:hidden" :aria-label="t('nav.menu')" @click="mobileNavOpen = true">
          <Menu class="h-5 w-5" />
        </button>

        <div class="relative min-w-0 flex-1 sm:max-w-md">
          <Search class="pointer-events-none absolute top-1/2 start-3.5 h-4 w-4 -translate-y-1/2 text-zinc-500" />
          <input
            v-model="ui.query"
            type="search"
            :placeholder="t('nav.searchPlaceholder')"
            :aria-label="t('nav.searchLabel')"
            class="field py-2.5 pe-3 ps-10 text-sm lg:pe-14"
            @keydown.escape="ui.query = ''"
          />
          <kbd class="pointer-events-none absolute top-1/2 end-3 hidden -translate-y-1/2 rounded-md bg-panel-3 px-1.5 py-0.5 text-[10px] text-zinc-500 lg:block">{{ modShortcut("K") }}</kbd>
        </div>

        <button class="btn btn-primary ms-auto px-3 sm:px-4" :aria-label="t('nav.new')" @click="ui.openEditor({ item: null })">
          <Plus class="h-4.5 w-4.5" /> <span class="hidden sm:inline">{{ t("nav.new") }}</span>
        </button>
        <button class="icon-btn md:hidden" :aria-label="t('nav.lock')" @click="onLock">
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
      <nav class="flex border-t border-line bg-panel pb-[env(safe-area-inset-bottom)] md:hidden" :aria-label="t('nav.mobile')">
        <RouterLink
          v-for="p in pages"
          :key="p.name"
          :to="{ name: p.name }"
          @click="onPage(p.name)"
          class="flex flex-1 flex-col items-center gap-1 py-2.5 text-[11px] transition-colors duration-150"
          :class="route.name === p.name ? 'font-medium text-accent-2' : 'text-zinc-500 hover:text-zinc-200'"
        >
          <component :is="p.icon" class="h-5 w-5" /> {{ t(p.shortKey) }}
        </RouterLink>
      </nav>
    </div>

    <!-- Mobile drawer -->
    <Transition name="drawer">
      <div v-if="mobileNavOpen" class="fixed inset-0 z-50 bg-black/65 backdrop-blur-sm md:hidden" @click.self="mobileNavOpen = false">
        <div class="drawer-panel flex h-full w-72 max-w-[85vw] flex-col bg-panel p-4 shadow-pop">
          <div class="mb-4 flex items-center justify-between">
            <Logo />
            <button class="icon-btn" :aria-label="t('common.close')" @click="mobileNavOpen = false"><X class="h-5 w-5" /></button>
          </div>
          <div class="min-h-0 flex-1 space-y-1 overflow-y-auto">
            <SidebarFilters active-class="nav-row-active" show-active @select="showFilter" @edit="editGroup" />
            <RouterLink :to="{ name: health.name }" class="nav-row" :class="{ 'nav-row-active': route.name === health.name }" @click="mobileNavOpen = false">
              <HeartPulse class="h-4 w-4 shrink-0" /> {{ t("nav.passwordHealth") }}
            </RouterLink>
          </div>
          <button class="nav-row mt-2 w-full" @click="onLock">
            <Lock class="h-4 w-4" /> {{ t("nav.lock") }}
          </button>
        </div>
      </div>
    </Transition>

    <ImportModal v-if="ui.importOpen" @close="ui.importOpen = false" />
    <QuickSearch v-if="ui.quickSearchOpen" />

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

    <!-- After the item editor, so it opens on top of it -->
    <GroupEditor
      v-if="ui.groupEditor"
      :name="ui.groupEditor.name"
      @cancel="ui.closeGroupEditor"
      @deleted="ui.closeGroupEditor"
      @saved="onGroupSaved"
    />
  </div>
</template>
