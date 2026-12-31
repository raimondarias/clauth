<script setup lang="ts">
import RecoveryCodeModal from "@/components/RecoveryCodeModal.vue";
import Toasts from "@/components/Toasts.vue";
</script>

<template>
  <RouterView />
  <RecoveryCodeModal />
  <Toasts />
</template>
