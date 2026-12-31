<script setup lang="ts">
import { useId } from "vue";
import { ChevronDown } from "lucide-vue-next";

const open = defineModel<boolean>({ default: false });
defineProps<{ label: string }>();
const id = useId();
</script>

<template>
  <div>
    <button
      type="button"
      class="flex cursor-pointer items-center gap-1.5 rounded-lg py-1 text-sm font-medium text-accent-2 transition-colors hover:text-white"
      :aria-expanded="open"
      :aria-controls="id"
      @click="open = !open"
    >
      {{ label }}
      <ChevronDown class="h-4 w-4 transition-transform duration-200 ease-soft" :class="open ? 'rotate-180' : ''" />
    </button>
    <div
      :id="id"
      class="grid transition-[grid-template-rows,opacity,visibility] duration-250 ease-soft"
      :class="open ? 'visible grid-rows-[1fr] opacity-100' : 'invisible grid-rows-[0fr] opacity-0'"
    >
      <!-- The padding keeps focus outlines from being clipped. -->
      <div class="-mx-1 min-h-0 overflow-hidden px-1">
        <div class="pt-3 pb-1"><slot /></div>
      </div>
    </div>
  </div>
</template>
