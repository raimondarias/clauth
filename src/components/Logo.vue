<script setup lang="ts">
import { useId } from "vue";

withDefaults(defineProps<{ size?: number; showWordmark?: boolean }>(), { size: 34, showWordmark: true });
const gradientId = useId();
</script>

<template>
  <span class="inline-flex items-center gap-2.5 select-none">
    <!-- Orbit mark: the C is the 2FA countdown ring around a keyhole. -->
    <svg :width="size" :height="size" viewBox="0 0 512 512" aria-hidden="true" class="shrink-0">
      <defs>
        <linearGradient :id="gradientId" x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" stop-color="#8b7bff" />
          <stop offset="1" stop-color="#4a3fd6" />
        </linearGradient>
      </defs>
      <rect width="512" height="512" rx="116" :fill="`url(#${gradientId})`" />
      <path d="M366.8 145.2A156 156 0 1 0 366.8 366.8" fill="none" stroke="#fff" stroke-width="58" stroke-linecap="round" />
      <circle cx="404" cy="256" r="29" fill="#5ef2b8" />
      <circle cx="256" cy="232" r="46" fill="#fff" />
      <path d="M234 258h44l18 76h-80z" fill="#fff" stroke="#fff" stroke-width="10" stroke-linejoin="round" />
    </svg>
    <span v-if="showWordmark" class="text-[17px] font-semibold tracking-tight text-zinc-50">Clauth</span>
  </span>
</template>
