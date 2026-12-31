<script setup lang="ts">
import { Plus } from "lucide-vue-next";
import GroupIcon from "./GroupIcon.vue";
import { useVaultStore } from "@/stores/vault";
import { useUiStore } from "@/stores/ui";

/** Group chips of a form. An empty string means no group. */
const model = defineModel<string>({ required: true });
const vault = useVaultStore();
const ui = useUiStore();

const chip = "flex max-w-full cursor-pointer items-center gap-1.5 rounded-lg border px-2.5 py-1.5 text-xs transition-colors";
const state = (on: boolean) =>
  on ? "border-accent bg-accent-soft text-white" : "border-transparent bg-panel-2 text-zinc-300 hover:bg-panel-3";
</script>

<template>
  <div role="group" aria-label="Group">
    <span class="field-label">Group</span>
    <div class="flex flex-wrap gap-1.5">
      <button type="button" :class="[chip, state(!model)]" :aria-pressed="!model" @click="model = ''">None</button>
      <button
        v-for="g in vault.groups"
        :key="g.name"
        type="button"
        :class="[chip, state(model === g.name)]"
        :aria-pressed="model === g.name"
        @click="model = g.name"
      >
        <GroupIcon :name="g.name" class="h-3.5 w-3.5" />
        <span class="truncate">{{ g.name }}</span>
      </button>
      <button type="button" :class="[chip, 'border-transparent text-accent-2 hover:bg-panel-3']" @click="ui.openGroupEditor({ name: null, onSaved: (name) => (model = name) })">
        <Plus class="h-3.5 w-3.5" /> New group
      </button>
    </div>
  </div>
</template>
