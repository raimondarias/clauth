<script setup lang="ts">
import { computed } from "vue";
import { Check } from "lucide-vue-next";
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
        class="h-1.5 flex-1 rounded-full transition-colors duration-300"
        :class="i <= result.score ? barColors[result.score] : 'bg-line'"
      />
    </div>
    <div class="flex items-center justify-between text-xs">
      <span :class="textColors[result.score]">{{ result.label }}</span>
      <span class="text-zinc-500">≈ {{ result.entropyBits }} bits</span>
    </div>
    <ul v-if="showChecks" class="space-y-1 pt-1">
      <li
        v-for="check in result.checks"
        :key="check.label"
        class="flex items-center gap-1.5 text-xs transition-colors duration-200"
        :class="check.passed ? 'text-mint' : 'text-zinc-500'"
      >
        <Check v-if="check.passed" class="h-3.5 w-3.5 shrink-0" />
        <span v-else class="h-3.5 w-3.5 shrink-0 text-center leading-none">○</span>
        {{ check.label }}
      </li>
    </ul>
  </div>
</template>
