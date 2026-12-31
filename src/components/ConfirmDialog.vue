<script setup lang="ts">
import { ref } from "vue";
import { useDialog } from "@/lib/useDialog";

defineProps<{ title: string; message: string; confirmLabel: string }>();
const emit = defineEmits<{ confirm: []; cancel: [] }>();

const dialog = ref<HTMLElement | null>(null);
useDialog(dialog, { onEscape: () => emit("cancel") });
</script>

<template>
  <div class="anim-fade fixed inset-0 z-[60] flex items-end justify-center bg-black/60 backdrop-blur-sm sm:items-center sm:p-4" @click.self="emit('cancel')">
    <div
      ref="dialog"
      class="anim-pop w-full max-w-sm rounded-t-2xl border border-line-2 bg-panel p-5 shadow-pop sm:rounded-2xl"
      role="dialog"
      aria-modal="true"
      aria-labelledby="confirm-title"
      aria-describedby="confirm-message"
    >
      <h2 id="confirm-title" class="text-base font-semibold break-words text-zinc-50">{{ title }}</h2>
      <p id="confirm-message" class="mt-2 text-sm leading-relaxed text-zinc-400">{{ message }}</p>
      <div class="mt-5 flex flex-wrap justify-end gap-2">
        <button type="button" class="btn btn-secondary" @click="emit('cancel')">Cancel</button>
        <button type="button" class="btn btn-danger-solid" @click="emit('confirm')">{{ confirmLabel }}</button>
      </div>
    </div>
  </div>
</template>
