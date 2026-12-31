<script setup lang="ts">
import { computed } from "vue";
import { CreditCard, StickyNote } from "lucide-vue-next";
import type { ItemKind } from "@/lib/types";

const props = withDefaults(defineProps<{ title: string; kind: ItemKind; size?: "md" | "lg" }>(), { size: "md" });

const HUES = [4, 28, 45, 142, 172, 199, 221, 248, 272, 318, 340];

const hue = computed(() => {
  let hash = 0;
  for (const ch of props.title.trim().toLowerCase()) hash = (hash * 31 + ch.codePointAt(0)!) >>> 0;
  return HUES[hash % HUES.length];
});
const letter = computed(() => Array.from(props.title.trim())[0]?.toUpperCase() ?? "?");
const isIcon = computed(() => props.kind === "card" || props.kind === "note");
</script>

<template>
  <span
    class="flex shrink-0 items-center justify-center font-semibold text-white select-none"
    :class="size === 'lg' ? 'h-14 w-14 rounded-2xl text-xl' : 'h-11 w-11 rounded-xl text-base'"
    :style="{
      background: isIcon
        ? 'var(--color-panel-3)'
        : `linear-gradient(145deg, hsl(${hue} 62% 56%), hsl(${hue} 58% 40%))`,
      boxShadow: 'inset 0 1px 0 rgb(255 255 255 / 0.18)',
    }"
    aria-hidden="true"
  >
    <CreditCard v-if="kind === 'card'" class="h-5 w-5 text-amber2" />
    <StickyNote v-else-if="kind === 'note'" class="h-5 w-5 text-accent-2" />
    <template v-else>{{ letter }}</template>
  </span>
</template>
