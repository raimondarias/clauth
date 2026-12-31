<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { useRouter } from "vue-router";
import { Fingerprint, Loader2 } from "lucide-vue-next";
import Logo from "@/components/Logo.vue";
import DriveRestore from "@/components/DriveRestore.vue";
import PasswordField from "@/components/PasswordField.vue";
import StrengthMeter from "@/components/StrengthMeter.vue";
import { useVaultStore } from "@/stores/vault";
import { MIN_MASTER_PASSWORD_LENGTH } from "@/lib/strength";
import { toast } from "@/lib/toast";

const vault = useVaultStore();
const router = useRouter();

const mode = ref<"unlock" | "recovery">("unlock");
const password = ref("");
const confirm = ref("");
const recoveryInput = ref("");
const error = ref("");
const pinInput = ref("");
/** Set when the user would rather type the password. */
const skipPin = ref(false);

const isCreate = computed(() => !vault.exists);
const canSubmit = computed(() => {
  if (vault.busy || vault.loading) return false;
  if (isCreate.value) {
    return (
      password.value.length >= MIN_MASTER_PASSWORD_LENGTH &&
      password.value === confirm.value &&
      password.value.length > 0
    );
  }
  if (mode.value === "recovery") return recoveryInput.value.trim().length > 0;
  return password.value.length > 0;
});

const offerBiometric = computed(
  () => !isCreate.value && mode.value === "unlock" && vault.biometric.enabled && vault.biometric.available,
);

const offerPin = computed(() => !isCreate.value && mode.value === "unlock" && vault.pin.ready && !skipPin.value);
onMounted(() => void vault.refreshPin());

async function onPin() {
  if (pinInput.value.length < 4 || vault.busy) return;
  error.value = "";
  try {
    await vault.unlockWithPin(pinInput.value);
    await router.replace({ name: "vault" });
  } catch (e) {
    error.value = vault.errMessage(e);
    pinInput.value = "";
  }
}

// Never prompts by itself: the user asks for it.
onMounted(() => void vault.refreshBiometric());

async function onBiometric() {
  error.value = "";
  try {
    await vault.unlockWithBiometric();
    await router.replace({ name: "vault" });
  } catch (e) {
    const message = vault.errMessage(e);
    if (message !== "biometric check was cancelled") error.value = message;
  }
}

async function onSubmit() {
  error.value = "";
  try {
    if (isCreate.value) {
      if (password.value.length < MIN_MASTER_PASSWORD_LENGTH) {
        error.value = `Use at least ${MIN_MASTER_PASSWORD_LENGTH} characters for your master password.`;
        return;
      }
      if (password.value !== confirm.value) {
        error.value = "Passwords do not match.";
        return;
      }
      await vault.createVault(password.value);
    } else if (mode.value === "recovery") {
      await vault.unlockWithRecovery(recoveryInput.value);
      toast("Unlocked with recovery code — set a new master password", "info");
      await router.replace({ name: "settings" });
      return;
    } else {
      await vault.unlock(password.value);
    }
    await router.replace({ name: "vault" });
  } catch (e) {
    error.value = vault.errMessage(e);
  }
}
</script>

<template>
  <div class="relative flex min-h-dvh items-center justify-center overflow-hidden bg-ink px-5 py-10">
    <div class="pointer-events-none absolute -top-48 left-1/2 h-96 w-[40rem] -translate-x-1/2 rounded-full bg-accent/15 blur-3xl" aria-hidden="true" />

    <div class="anim-pop relative w-full max-w-sm">
      <div class="mb-8 flex flex-col items-center text-center">
        <Logo :size="60" :show-wordmark="false" />
        <h1 class="mt-5 text-2xl font-semibold tracking-tight text-zinc-50">
          {{ vault.loading ? "Clauth" : isCreate ? "Welcome to Clauth" : mode === "recovery" ? "Use your recovery code" : "Welcome back" }}
        </h1>
        <p v-if="!vault.loading" class="mt-2 text-sm leading-relaxed text-zinc-400">
          {{
            offerPin
              ? "Enter your PIN to open your vault."
              : isCreate
              ? "Choose one strong password. It locks everything, and nobody can reset it for you."
              : mode === "recovery"
                ? "You will choose a new password next."
                : "Enter your password to open your vault."
          }}
        </p>
      </div>

      <div v-if="vault.loading" class="flex items-center justify-center gap-2 py-10 text-sm text-zinc-400">
        <Loader2 class="h-4 w-4 animate-spin" /> Loading…
      </div>

      <form v-else-if="offerPin" class="space-y-4" @submit.prevent="onPin">
        <p v-if="error" class="alert-error" role="alert">{{ error }}</p>
        <button v-if="offerBiometric" type="button" class="btn btn-secondary btn-lg w-full" :disabled="vault.busy" @click="onBiometric">
          <Fingerprint class="h-5 w-5" /> Unlock with {{ vault.biometric.name }}
        </button>
        <input
          v-model="pinInput"
          type="password"
          inputmode="numeric"
          autocomplete="off"
          maxlength="8"
          aria-label="PIN"
          placeholder="PIN"
          class="field text-center font-mono text-2xl tracking-[0.5em] placeholder:tracking-normal"
          autofocus
          @input="pinInput = pinInput.replace(/\D/g, '')"
        />
        <button type="submit" class="btn btn-primary btn-lg w-full" :disabled="pinInput.length < 4 || vault.busy">
          <Loader2 v-if="vault.busy" class="h-4 w-4 animate-spin" /> {{ vault.busy ? "Unlocking…" : "Unlock" }}
        </button>
        <button type="button" class="btn btn-ghost w-full text-zinc-400" @click="skipPin = true; error = ''">Use master password</button>
      </form>

      <form v-else class="space-y-4" @submit.prevent="onSubmit">
        <p v-if="error" class="alert-error" role="alert">{{ error }}</p>

        <button v-if="offerBiometric" type="button" class="btn btn-secondary btn-lg w-full" :disabled="vault.busy" @click="onBiometric">
          <Fingerprint class="h-5 w-5" /> Unlock with {{ vault.biometric.name }}
        </button>

        <template v-if="isCreate || mode === 'unlock'">
          <div>
            <PasswordField
              v-model="password"
              :label="isCreate ? 'Master password' : undefined"
              :placeholder="isCreate ? 'At least 12 characters' : 'Master password'"
              :autocomplete="isCreate ? 'new-password' : 'current-password'"
              :hint="isCreate && !password ? 'A few random words are easy to remember and hard to guess.' : undefined"
            />
            <StrengthMeter v-if="isCreate" class="mt-2" :password="password" :min="MIN_MASTER_PASSWORD_LENGTH" />
          </div>
          <PasswordField v-if="isCreate" v-model="confirm" label="Repeat it" autocomplete="new-password" />
        </template>

        <div v-else>
          <label class="field-label" for="recovery-input">Recovery code</label>
          <textarea
            id="recovery-input"
            v-model="recoveryInput"
            rows="3"
            class="field field-mono tracking-wider"
            placeholder="XXXX-XXXX-XXXX-…"
            autocomplete="off"
            spellcheck="false"
          />
        </div>

        <button type="submit" class="btn btn-primary btn-lg w-full" :disabled="!canSubmit">
          <Loader2 v-if="vault.busy" class="h-4 w-4 animate-spin" />
          <template v-if="vault.busy">{{ isCreate ? "Creating…" : "Unlocking…" }}</template>
          <template v-else>{{ isCreate ? "Create vault" : "Unlock" }}</template>
        </button>

        <button
          v-if="!isCreate"
          type="button"
          class="btn btn-ghost w-full text-zinc-400"
          @click="mode = mode === 'unlock' ? 'recovery' : 'unlock'; error = ''"
        >
          {{ mode === "unlock" ? "Forgot your password?" : "Use my password" }}
        </button>
      </form>

      <DriveRestore v-if="!vault.loading && isCreate" class="mt-3" @restored="password = ''; confirm = ''; error = ''" />

      <p v-if="vault.mode === 'demo'" class="mt-6 text-center text-xs text-amber2">Demo mode. Sample data only.</p>
    </div>
  </div>
</template>
