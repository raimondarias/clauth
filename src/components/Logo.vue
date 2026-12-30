<script setup lang="ts">
withDefaults(defineProps<{ size?: number; showWordmark?: boolean }>(), { size: 34, showWordmark: true });
</script>

<template>
  <span class="inline-flex items-center gap-2.5 select-none">
    <svg :width="size" :height="size" viewBox="0 0 64 64" aria-hidden="true" class="shrink-0">
      <rect width="64" height="64" rx="14" fill="#6e6bf2" />
      <path
        d="M32 14a10 10 0 0 1 10 10v2h3a3 3 0 0 1 3 3v20a3 3 0 0 1-3 3H19a3 3 0 0 1-3-3V29a3 3 0 0 1 3-3h3v-2a10 10 0 0 1 10-10zm0 6a4 4 0 0 0-4 4v2h8v-2a4 4 0 0 0-4-4zm0 18a3.5 3.5 0 0 0-1.7 6.6L29.2 49a2.8 2.8 0 1 0 5.6 0l-1.1-4.4A3.5 3.5 0 0 0 32 38z"
        fill="#fff"
      />
    </svg>
    <span v-if="showWordmark" class="text-[17px] font-semibold tracking-tight text-zinc-50">Clauth</span>
  </span>
</template>
