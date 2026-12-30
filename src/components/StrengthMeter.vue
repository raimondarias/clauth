<script setup lang="ts">
import { computed } from "vue";
import { assessPassword } from "@/lib/strength";

const props = defineProps<{ password: string; showChecks?: boolean }>();
const result = computed(() => assessPassword(props.password));

const barColors = ["bg-rose2", "bg-amber2", "bg-amber2", "bg-mint", "bg-mint"];
const textColors = ["text-rose2", "text-amber2", "text-amber2", "text-mint", "text-mint"];
</script>

<template>
  <div v-if="password.length > 0" class="space-y-2">
    <div class="flex items-center gap-1.5" aria-hidden="true">
      <span
        v-for="i in 4"
        :key="i"
        class="h-1.5 flex-1 rounded-full transition-colors"
        :class="i <= result.score ? barColors[result.score] : 'bg-line'"
      />
    </div>
    <div class="flex items-center justify-between text-xs">
      <span :class="textColors[result.score]">{{ result.label }}</span>
      <span class="text-zinc-500">≈ {{ result.entropyBits }} bits of entropy</span>
    </div>
    <ul v-if="showChecks" class="space-y-1 pt-1">
      <li
        v-for="check in result.checks"
        :key="check.label"
        class="flex items-center gap-2 text-xs"
        :class="check.passed ? 'text-mint' : 'text-zinc-500'"
      >
        <span aria-hidden="true">{{ check.passed ? "✓" : "○" }}</span>
        {{ check.label }}
      </li>
    </ul>
  </div>
</template>
