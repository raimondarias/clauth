<script setup lang="ts">
import { computed } from "vue";
import { useVaultStore } from "@/stores/vault";
import { groupColor, groupIcon } from "@/lib/groups";

/** The colored icon of the group with this name. */
const props = defineProps<{ name: string }>();
const vault = useVaultStore();
const group = computed(() => vault.groups.find((g) => g.name === props.name));
</script>

<template>
  <component
    :is="groupIcon(group?.icon ?? '')"
    class="shrink-0"
    :style="{ color: groupColor(group?.color ?? '') }"
    aria-hidden="true"
  />
</template>
