<script setup lang="ts">
import { ref, useId } from "vue";
import { ArrowLeft, X } from "lucide-vue-next";
import { useDialog } from "@/lib/useDialog";

defineProps<{ title: string; back?: boolean; busy?: boolean }>();
const emit = defineEmits<{ close: []; back: [] }>();

const dialog = ref<HTMLElement | null>(null);
const titleId = useId();
useDialog(dialog, { onEscape: () => emit("close") });
</script>

<template>
  <Transition name="modal" appear>
    <div class="overlay z-50" @click.self="emit('close')">
      <div
        ref="dialog"
        role="dialog"
        aria-modal="true"
        :aria-labelledby="titleId"
        class="modal-card sheet flex max-h-[94dvh] w-full max-w-lg flex-col overflow-hidden"
      >
        <div class="flex items-center gap-2 px-5 pt-4 pb-2 sm:px-6">
          <button v-if="back" type="button" class="icon-btn -ml-2" aria-label="Back" @click="emit('back')">
            <ArrowLeft class="h-5 w-5" />
          </button>
          <h2 :id="titleId" class="min-w-0 flex-1 truncate text-lg font-semibold tracking-tight text-zinc-50">{{ title }}</h2>
          <button type="button" class="icon-btn -mr-2 disabled:opacity-40" aria-label="Close" :disabled="busy" @click="emit('close')">
            <X class="h-5 w-5" />
          </button>
        </div>
        <slot />
      </div>
    </div>
  </Transition>
</template>
