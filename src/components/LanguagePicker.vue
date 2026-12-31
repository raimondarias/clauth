<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import { Check, ChevronDown, Globe } from "lucide-vue-next";
import LanguageFlag from "./LanguageFlag.vue";
import { LANGUAGES, languageOption, resolveLocale } from "@/lib/i18n";
import { useSettingsStore } from "@/stores/settings";

const props = withDefaults(defineProps<{ compact?: boolean }>(), { compact: false });

const { t } = useI18n();
const settings = useSettingsStore();
const open = ref(false);
const root = ref<HTMLElement | null>(null);

const resolved = computed(() => resolveLocale(settings.language));
const current = computed(() => languageOption(resolved.value));

function choose(code: string) {
  settings.language = code;
  open.value = false;
}

function onPointerDown(event: PointerEvent) {
  if (!open.value) return;
  if (!root.value?.contains(event.target as Node)) open.value = false;
}

function onKeydown(event: KeyboardEvent) {
  if (event.key === "Escape") open.value = false;
}

onMounted(() => {
  document.addEventListener("pointerdown", onPointerDown);
  document.addEventListener("keydown", onKeydown);
});
onBeforeUnmount(() => {
  document.removeEventListener("pointerdown", onPointerDown);
  document.removeEventListener("keydown", onKeydown);
});
</script>

<template>
  <div v-if="props.compact" ref="root" class="relative">
    <button
      type="button"
      class="btn btn-ghost btn-sm gap-2 px-2.5 text-zinc-300"
      :aria-label="t('language.pickerLabel')"
      :aria-expanded="open"
      aria-haspopup="listbox"
      @click="open = !open"
    >
      <LanguageFlag :flag="current.flag" />
      <span class="max-w-[9rem] truncate">{{ current.nativeName }}</span>
      <ChevronDown class="h-3.5 w-3.5 text-zinc-500" />
    </button>

    <div
      v-if="open"
      class="anim-fade absolute end-0 z-50 mt-2 max-h-[calc(100dvh-5rem)] w-72 max-w-[calc(100vw-2rem)] overflow-y-auto rounded-2xl bg-panel p-2 shadow-pop"
      role="listbox"
      :aria-label="t('language.title')"
    >
        <button
          type="button"
          role="option"
          :aria-selected="settings.language === 'auto'"
          class="flex w-full cursor-pointer items-center gap-2.5 rounded-xl border px-3 py-2 text-start text-sm transition-colors"
          :class="
            settings.language === 'auto'
              ? 'border-accent bg-accent-soft font-medium text-white'
              : 'border-transparent text-zinc-300 hover:bg-panel-2 hover:text-zinc-50'
          "
          @click="choose('auto')"
        >
          <Globe class="h-4 w-4 shrink-0 text-zinc-400" />
          <span class="min-w-0 flex-1 truncate">{{ t("language.system") }}</span>
          <Check v-if="settings.language === 'auto'" class="h-4 w-4 shrink-0 text-accent-2" />
        </button>
        <div class="mt-1.5 grid grid-cols-2 gap-1">
          <button
            v-for="lang in LANGUAGES"
            :key="lang.code"
            type="button"
            role="option"
            :aria-selected="settings.language === lang.code"
            class="flex min-w-0 cursor-pointer items-center gap-2 rounded-xl border px-2.5 py-2 text-start text-[13px] transition-colors"
            :class="
              settings.language === lang.code
                ? 'border-accent bg-accent-soft font-medium text-white'
                : 'border-transparent text-zinc-300 hover:bg-panel-2 hover:text-zinc-50'
            "
            @click="choose(lang.code)"
          >
            <LanguageFlag :flag="lang.flag" />
            <span class="min-w-0 flex-1 truncate">{{ lang.nativeName }}</span>
            <Check v-if="settings.language === lang.code" class="h-3.5 w-3.5 shrink-0 text-accent-2" />
          </button>
      </div>
    </div>
  </div>

  <div v-else class="panel p-3">
    <button
      type="button"
      :aria-pressed="settings.language === 'auto'"
      class="mb-2.5 flex w-full cursor-pointer items-center gap-3 rounded-xl border px-3.5 py-2.5 text-start text-sm transition-colors"
      :class="
        settings.language === 'auto'
          ? 'border-accent bg-accent-soft font-medium text-white'
          : 'border-line bg-panel-2 text-zinc-300 hover:bg-panel-3 hover:text-zinc-50'
      "
      @click="choose('auto')"
    >
      <Globe class="h-4 w-4 shrink-0 text-zinc-400" />
      <span class="min-w-0 flex-1">{{ t("language.system") }}</span>
      <Check v-if="settings.language === 'auto'" class="h-4 w-4 shrink-0 text-accent-2" />
    </button>
    <div class="grid grid-cols-2 gap-2 sm:grid-cols-3" role="group" :aria-label="t('language.title')">
      <button
        v-for="lang in LANGUAGES"
        :key="lang.code"
        type="button"
        :aria-pressed="settings.language === lang.code"
        class="flex min-w-0 cursor-pointer items-center gap-2.5 rounded-xl border px-3 py-2.5 text-start text-[13px] transition-colors"
        :class="
          settings.language === lang.code
            ? 'border-accent bg-accent-soft font-medium text-white'
            : 'border-line bg-panel-2 text-zinc-300 hover:bg-panel-3 hover:text-zinc-50'
        "
        @click="choose(lang.code)"
      >
        <LanguageFlag :flag="lang.flag" />
        <span class="min-w-0 flex-1 truncate">{{ lang.nativeName }}</span>
        <Check v-if="settings.language === lang.code" class="h-3.5 w-3.5 shrink-0 text-accent-2" />
      </button>
    </div>
  </div>
</template>
