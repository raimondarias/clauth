<script setup lang="ts">
const model = defineModel<boolean>({ default: false });
defineProps<{ label?: string; disabled?: boolean }>();
</script>

<template>
  <button
    type="button"
    class="switch disabled:cursor-not-allowed disabled:opacity-40"
    :class="model ? 'bg-accent switch-on' : 'bg-panel-3 hover:bg-line-2'"
    role="switch"
    :aria-checked="model"
    :aria-label="label"
    :disabled="disabled"
    @click="model = !model"
  >
    <span class="switch-knob" />
  </button>
</template>
