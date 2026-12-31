<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { useRouter } from "vue-router";
import { useI18n } from "vue-i18n";
import { Fingerprint, Loader2 } from "lucide-vue-next";
import Logo from "@/components/Logo.vue";
import DriveRestore from "@/components/DriveRestore.vue";
import PasswordField from "@/components/PasswordField.vue";
import StrengthMeter from "@/components/StrengthMeter.vue";
import LanguagePicker from "@/components/LanguagePicker.vue";
import { useVaultStore } from "@/stores/vault";
import { MIN_MASTER_PASSWORD_LENGTH } from "@/lib/strength";
import { formatNumber } from "@/lib/i18n";
import { toast } from "@/lib/toast";

const vault = useVaultStore();
const router = useRouter();
const { t } = useI18n();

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

const biometricName = computed(() =>
  vault.biometric.name === "Biometrics" ? t("biometrics.generic") : vault.biometric.name,
);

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
    if (message !== t("errors.biometricCancelled")) error.value = message;
  }
}

async function onSubmit() {
  error.value = "";
  try {
    if (isCreate.value) {
      if (password.value.length < MIN_MASTER_PASSWORD_LENGTH) {
        error.value = t("errors.masterPasswordTooShort", { count: formatNumber(MIN_MASTER_PASSWORD_LENGTH) });
        return;
      }
      if (password.value !== confirm.value) {
        error.value = t("password.mismatch");
        return;
      }
      await vault.createVault(password.value);
    } else if (mode.value === "recovery") {
      await vault.unlockWithRecovery(recoveryInput.value);
      toast(t("unlock.recoveryToast"), "info");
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
    <div class="pointer-events-none absolute -top-48 inset-x-0 mx-auto h-96 w-[40rem] rounded-full bg-accent/15 blur-3xl" aria-hidden="true" />

    <div class="absolute end-4 top-4 z-10">
      <LanguagePicker compact />
    </div>

    <div class="anim-pop relative w-full max-w-sm">
      <div class="mb-8 flex flex-col items-center text-center">
        <Logo :size="60" :show-wordmark="false" />
        <h1 class="mt-5 text-2xl font-semibold tracking-tight text-zinc-50">
          {{
            vault.loading
              ? "Clauth"
              : isCreate
                ? t("unlock.welcomeToClauth")
                : mode === "recovery"
                  ? t("unlock.useRecoveryCode")
                  : t("unlock.welcomeBack")
          }}
        </h1>
        <p v-if="!vault.loading" class="mt-2 text-sm leading-relaxed text-zinc-400">
          {{
            offerPin
              ? t("unlock.enterPinBody")
              : isCreate
                ? t("unlock.createBody")
                : mode === "recovery"
                  ? t("unlock.recoveryBody")
                  : t("unlock.enterPasswordBody")
          }}
        </p>
      </div>

      <div v-if="vault.loading" class="flex items-center justify-center gap-2 py-10 text-sm text-zinc-400">
        <Loader2 class="h-4 w-4 animate-spin" /> {{ t("unlock.loading") }}
      </div>

      <form v-else-if="offerPin" class="space-y-4" @submit.prevent="onPin">
        <p v-if="error" class="alert-error" role="alert">{{ error }}</p>
        <button v-if="offerBiometric" type="button" class="btn btn-secondary btn-lg w-full" :disabled="vault.busy" @click="onBiometric">
          <Fingerprint class="h-5 w-5" /> {{ t("unlock.unlockWithBiometric", { name: biometricName }) }}
        </button>
        <input
          v-model="pinInput"
          type="password"
          dir="ltr"
          inputmode="numeric"
          autocomplete="off"
          maxlength="8"
          :aria-label="t('unlock.pinLabel')"
          :placeholder="t('unlock.pinLabel')"
          class="field text-center font-mono text-2xl tracking-[0.5em] placeholder:tracking-normal"
          autofocus
          @input="pinInput = pinInput.replace(/\D/g, '')"
        />
        <button type="submit" class="btn btn-primary btn-lg w-full" :disabled="pinInput.length < 4 || vault.busy">
          <Loader2 v-if="vault.busy" class="h-4 w-4 animate-spin" /> {{ vault.busy ? t("unlock.unlocking") : t("unlock.unlock") }}
        </button>
        <button type="button" class="btn btn-ghost w-full text-zinc-400" @click="skipPin = true; error = ''">{{ t("unlock.useMasterPassword") }}</button>
      </form>

      <form v-else class="space-y-4" @submit.prevent="onSubmit">
        <p v-if="error" class="alert-error" role="alert">{{ error }}</p>

        <button v-if="offerBiometric" type="button" class="btn btn-secondary btn-lg w-full" :disabled="vault.busy" @click="onBiometric">
          <Fingerprint class="h-5 w-5" /> {{ t("unlock.unlockWithBiometric", { name: biometricName }) }}
        </button>

        <template v-if="isCreate || mode === 'unlock'">
          <div>
            <PasswordField
              v-model="password"
              :label="isCreate ? t('unlock.masterPassword') : undefined"
              :placeholder="isCreate ? t('unlock.atLeastChars', { count: formatNumber(MIN_MASTER_PASSWORD_LENGTH) }) : t('unlock.masterPassword')"
              :autocomplete="isCreate ? 'new-password' : 'current-password'"
              :hint="isCreate && !password ? t('unlock.hintWords') : undefined"
            />
            <StrengthMeter v-if="isCreate" class="mt-2" :password="password" :min="MIN_MASTER_PASSWORD_LENGTH" />
          </div>
          <PasswordField v-if="isCreate" v-model="confirm" :label="t('unlock.repeatIt')" autocomplete="new-password" />
        </template>

        <div v-else>
          <label class="field-label" for="recovery-input">{{ t("unlock.recoveryCode") }}</label>
          <textarea
            id="recovery-input"
            v-model="recoveryInput"
            dir="ltr"
            rows="3"
            class="field field-mono tracking-wider"
            :placeholder="t('unlock.recoveryPlaceholder')"
            autocomplete="off"
            spellcheck="false"
          />
        </div>

        <button type="submit" class="btn btn-primary btn-lg w-full" :disabled="!canSubmit">
          <Loader2 v-if="vault.busy" class="h-4 w-4 animate-spin" />
          <template v-if="vault.busy">{{ isCreate ? t("unlock.creating") : t("unlock.unlocking") }}</template>
          <template v-else>{{ isCreate ? t("unlock.createVault") : t("unlock.unlock") }}</template>
        </button>

        <button
          v-if="!isCreate"
          type="button"
          class="btn btn-ghost w-full text-zinc-400"
          @click="mode = mode === 'unlock' ? 'recovery' : 'unlock'; error = ''"
        >
          {{ mode === "unlock" ? t("unlock.forgotPassword") : t("unlock.useMyPassword") }}
        </button>
      </form>

      <DriveRestore v-if="!vault.loading && isCreate" class="mt-3" @restored="password = ''; confirm = ''; error = ''" />

      <p v-if="vault.mode === 'demo'" class="mt-6 text-center text-xs text-amber2">{{ t("unlock.demo") }}</p>
    </div>
  </div>
</template>
