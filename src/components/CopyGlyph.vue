<script setup lang="ts">
import { Check, Copy } from "lucide-vue-next";

defineProps<{ copied: boolean }>();
</script>

<template>
  <span class="relative inline-flex h-4 w-4 shrink-0" aria-hidden="true">
    <Transition name="swap">
      <Check v-if="copied" class="absolute inset-0 h-4 w-4 text-mint" />
      <Copy v-else class="absolute inset-0 h-4 w-4" />
    </Transition>
  </span>
</template>
