<script setup lang="ts">
const model = defineModel<boolean>({ default: false });
defineProps<{ label?: string }>();
</script>

<template>
  <button
    type="button"
    class="switch"
    :class="model ? 'bg-accent switch-on' : 'bg-panel-3 hover:bg-line-2'"
    role="switch"
    :aria-checked="model"
    :aria-label="label"
    @click="model = !model"
  >
    <span class="switch-knob" />
  </button>
</template>
