<script setup lang="ts">
import RecoveryCodeModal from "@/components/RecoveryCodeModal.vue";
import Toasts from "@/components/Toasts.vue";
import PairingDialog from "@/components/PairingDialog.vue";
</script>

<template>
  <RouterView />
  <RecoveryCodeModal />
  <PairingDialog />
  <Toasts />
</template>
