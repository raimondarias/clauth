<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import { formatNumber } from "@/lib/i18n";

const props = withDefaults(defineProps<{ remaining: number; period: number; size?: number }>(), { size: 40 });

const { t } = useI18n();
const LENGTH = 2 * Math.PI * 15;
// Aim one second ahead and let the transition get there, so the ring never steps.
const offset = computed(() => LENGTH * (1 - Math.max(props.remaining - 1, 0) / (props.period || 30)));
const urgent = computed(() => props.remaining <= 5);
</script>

<template>
  <span
    class="relative inline-flex shrink-0 items-center justify-center"
    :style="{ width: `${size}px`, height: `${size}px` }"
    role="img"
    :aria-label="t('countdown.aria', { count: formatNumber(remaining) }, remaining)"
  >
    <svg viewBox="0 0 36 36" class="h-full w-full -rotate-90">
      <circle cx="18" cy="18" r="15" fill="none" stroke="currentColor" stroke-width="3" class="text-panel-3" />
      <circle
        cx="18"
        cy="18"
        r="15"
        fill="none"
        stroke="currentColor"
        stroke-width="3"
        stroke-linecap="round"
        :stroke-dasharray="LENGTH"
        :stroke-dashoffset="offset"
        :class="urgent ? 'text-amber2' : 'text-accent-2'"
        :style="{ transition: remaining >= period ? 'none' : 'stroke-dashoffset 1s linear, color 0.3s' }"
      />
    </svg>
    <span class="absolute font-semibold tabular-nums" :class="urgent ? 'text-amber2' : 'text-zinc-100'" :style="{ fontSize: `${Math.round(size * 0.3)}px` }">
      {{ formatNumber(remaining) }}<span class="font-normal opacity-60">{{ t("countdown.secondsShort", { count: "" }) }}</span>
    </span>
  </span>
</template>
