<script setup lang="ts">
import { CheckCircle2, AlertCircle, Info, X } from "lucide-vue-next";
import { toasts, dismissToast } from "@/lib/toast";
</script>

<template>
  <div class="pointer-events-none fixed bottom-4 left-1/2 z-[100] flex w-full max-w-sm -translate-x-1/2 flex-col gap-2 px-4 sm:left-auto sm:right-4 sm:translate-x-0 sm:px-0">
    <div
      v-for="t in toasts"
      :key="t.id"
      class="anim-toast pointer-events-auto flex items-start gap-2.5 rounded-xl border border-line-2 bg-panel-3 px-3.5 py-3 shadow-2xl shadow-black/50"
      role="status"
    >
      <CheckCircle2 v-if="t.kind === 'success'" class="mt-0.5 h-4.5 w-4.5 shrink-0 text-mint" />
      <AlertCircle v-else-if="t.kind === 'error'" class="mt-0.5 h-4.5 w-4.5 shrink-0 text-rose2" />
      <Info v-else class="mt-0.5 h-4.5 w-4.5 shrink-0 text-accent-2" />
      <p class="flex-1 text-sm text-zinc-100">{{ t.message }}</p>
      <button class="rounded p-0.5 text-zinc-500 hover:text-zinc-200" @click="dismissToast(t.id)" aria-label="Dismiss">
        <X class="h-4 w-4" />
      </button>
    </div>
  </div>
</template>
