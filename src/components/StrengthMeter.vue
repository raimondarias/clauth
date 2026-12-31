<script setup lang="ts">
import { computed } from "vue";
import { assessPassword } from "@/lib/strength";

const props = defineProps<{ password: string; min?: number }>();
const result = computed(() => assessPassword(props.password));
const missing = computed(() => Math.max((props.min ?? 0) - props.password.length, 0));

const barColors = ["bg-rose2", "bg-amber2", "bg-amber2", "bg-mint", "bg-mint"];
const textColors = ["text-rose2", "text-amber2", "text-amber2", "text-mint", "text-mint"];
</script>

<template>
  <div v-if="password.length > 0">
    <div class="flex items-center gap-1" aria-hidden="true">
      <span
        v-for="i in 4"
        :key="i"
        class="h-1 flex-1 rounded-full transition-colors duration-300"
        :class="i <= Math.max(result.score, 1) ? barColors[result.score] : 'bg-panel-3'"
      />
    </div>
    <p class="mt-1.5 flex justify-between gap-2 text-xs">
      <span :class="textColors[result.score]">{{ result.label }}</span>
      <span v-if="missing" class="text-zinc-500">{{ missing }} more character{{ missing === 1 ? "" : "s" }} needed</span>
    </p>
  </div>
</template>
