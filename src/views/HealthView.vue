<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { ChevronRight, PartyPopper, ShieldCheck, ShieldAlert } from "lucide-vue-next";
import ItemAvatar from "@/components/ItemAvatar.vue";
import { useVaultStore } from "@/stores/vault";
import { useUiStore } from "@/stores/ui";
import { formatNumber, formatPercent } from "@/lib/i18n";
import type { HealthReport, VaultItem } from "@/lib/types";

const vault = useVaultStore();
const ui = useUiStore();
const { t } = useI18n();

const report = ref<HealthReport | null>(null);
const error = ref("");
let latest = 0;

async function check() {
  const run = ++latest;
  try {
    const result = await vault.passwordHealth();
    if (run !== latest) return;
    report.value = result;
    error.value = "";
  } catch (e) {
    if (run === latest) error.value = vault.errMessage(e);
  }
}

// The revision changes once an edit has been saved.
watch(() => vault.revision, check, { immediate: true });

function lookUp(ids: string[]): VaultItem[] {
  return ids.flatMap((id) => vault.items.find((i) => i.id === id) ?? []);
}

const weak = computed(() => lookUp(report.value?.weak ?? []));
const reused = computed(() => (report.value?.reused ?? []).map(lookUp).filter((g) => g.length > 1));
const sections = computed(() => [
  ...(weak.value.length
    ? [{ title: t("health.weakTitle"), note: t("health.weakNote"), groups: [weak.value] }]
    : []),
  ...(reused.value.length
    ? [{ title: t("health.reusedTitle"), note: t("health.reusedNote"), groups: reused.value }]
    : []),
]);

const checked = computed(() => report.value?.checked ?? 0);
const good = computed(() => {
  const bad = new Set([...(report.value?.weak ?? []), ...(report.value?.reused.flat() ?? [])]);
  return checked.value - bad.size;
});
const score = computed(() => (checked.value ? Math.floor((good.value / checked.value) * 100) : 100));
const verdict = computed(() => {
  if (score.value === 100) return t("health.verdictExcellent");
  if (score.value >= 80) return t("health.verdictGood");
  if (score.value >= 50) return t("health.verdictImprove");
  return t("health.verdictAttention");
});
const tone = computed(() => (score.value >= 80 ? "text-mint" : "text-amber2"));
</script>

<template>
  <div class="flex h-full flex-col overflow-y-auto">
    <div class="mx-auto w-full max-w-2xl space-y-7 px-4 pt-2 pb-10 sm:px-6">
      <h1 class="page-title">{{ t("nav.passwordHealth") }}</h1>

      <p v-if="error" class="alert-error" role="alert">{{ error }}</p>

      <template v-else-if="report">
        <div v-if="!checked" class="panel flex flex-col items-center gap-2 px-5 py-10 text-center">
          <ShieldCheck class="h-9 w-9 text-accent-2" />
          <p class="text-lg font-semibold text-zinc-100">{{ t("health.noPasswordsTitle") }}</p>
          <p class="text-sm text-zinc-400">{{ t("health.noPasswordsBody") }}</p>
        </div>

        <div v-else-if="!sections.length" class="panel flex flex-col items-center gap-2 px-5 py-10 text-center">
          <PartyPopper class="h-9 w-9 text-mint" />
          <p class="text-lg font-semibold text-zinc-100">{{ t("health.allClear") }}</p>
          <p class="text-sm text-zinc-400">
            {{ t("health.allStrong", { count: formatNumber(checked) }, checked) }}
          </p>
        </div>

        <div v-else class="panel p-5">
          <div class="flex items-center gap-4">
            <ShieldAlert class="h-9 w-9 shrink-0" :class="tone" />
            <div class="min-w-0 flex-1">
              <p class="text-lg font-semibold text-zinc-100">{{ verdict }}</p>
              <p class="text-sm text-zinc-400">
                {{ t("health.goodOf", { good: formatNumber(good), count: formatNumber(checked) }, checked) }}
              </p>
            </div>
            <p class="text-3xl font-semibold tabular-nums" :class="tone" dir="ltr">{{ formatPercent(score / 100) }}</p>
          </div>
          <div class="mt-4 h-1.5 overflow-hidden rounded-full bg-panel-3" aria-hidden="true">
            <div class="h-full rounded-full" :class="score >= 80 ? 'bg-mint' : 'bg-amber2'" :style="{ width: `${score}%` }" />
          </div>
        </div>

        <section v-for="s in sections" :key="s.title" :aria-label="s.title">
          <h2 class="section-title">{{ s.title }}</h2>
          <p class="mb-2 px-1 text-xs text-zinc-500">{{ s.note }}</p>
          <div class="space-y-3">
            <div v-for="group in s.groups" :key="group[0].id" class="panel divide-y divide-line overflow-hidden">
              <button
                v-for="item in group"
                :key="item.id"
                type="button"
                class="row cursor-pointer py-3 -outline-offset-2 hover:bg-panel-2"
                @click="ui.openEditor({ item })"
              >
                <ItemAvatar :title="item.title" :kind="item.kind" />
                <span class="min-w-0 flex-1">
                  <span class="block truncate text-start text-[15px] text-zinc-100" dir="auto">{{ item.title }}</span>
                  <span class="block truncate text-start text-[13px] text-zinc-500" dir="ltr">{{ item.username || item.url }}</span>
                </span>
                <ChevronRight class="h-4.5 w-4.5 shrink-0 text-zinc-600 rtl:rotate-180" />
              </button>
            </div>
          </div>
        </section>
      </template>
    </div>
  </div>
</template>
