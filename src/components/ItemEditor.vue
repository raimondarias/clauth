<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { X, Link2, ShieldCheck, KeyRound } from "lucide-vue-next";
import PasswordField from "./PasswordField.vue";
import Switch from "./Switch.vue";
import StrengthMeter from "./StrengthMeter.vue";
import ConfirmDialog from "./ConfirmDialog.vue";
import { useVaultStore, newId, nowSeconds } from "@/stores/vault";
import { copyText } from "@/lib/clipboard";
import { toast } from "@/lib/toast";
import { useDialog } from "@/lib/useDialog";
import type { ItemKind, TotpAlgorithm, VaultItem } from "@/lib/types";

const props = defineProps<{
  /** Existing item to edit, or null for a new item of `presetKind`. */
  item: VaultItem | null;
  presetKind?: ItemKind;
  prefillPassword?: string;
  prefillTitle?: string;
}>();

const emit = defineEmits<{ cancel: []; saved: [] }>();
const vault = useVaultStore();

const kind = ref<ItemKind>(props.item?.kind ?? props.presetKind ?? "login");
const title = ref(props.item?.title ?? props.prefillTitle ?? "");
const username = ref(props.item?.username ?? "");
const password = ref<string>(props.prefillPassword ?? "");
const url = ref(props.item?.url ?? "");
const cardholderName = ref(props.item?.cardholderName ?? "");
const cardNumber = ref("");
const cardExpiry = ref(props.item?.cardExpiry ?? "");
const cardCvc = ref("");
const notes = ref(props.item?.notes ?? "");
const tagsText = ref((props.item?.tags ?? []).join(", "));
const folder = ref(props.item?.folder ?? "");
const favorite = ref(props.item?.favorite ?? false);
const saving = ref(false);
const error = ref("");
/** False until stored secrets are loaded; unloaded secrets are never overwritten. */
const secretsLoaded = ref(!props.item);

const showTotp = ref(
  kind.value === "totp" || !!props.item?.totp,
);
const totpSecret = ref("");
const totpIssuer = ref(props.item?.totp?.issuer ?? "");
const totpAccount = ref(props.item?.totp?.account ?? props.item?.username ?? "");
const totpDigits = ref(props.item?.totp?.digits ?? 6);
const totpPeriod = ref(props.item?.totp?.period ?? 30);
const totpAlgorithm = ref<TotpAlgorithm>(props.item?.totp?.algorithm ?? "SHA1");
const otpauthUri = ref("");

const isEdit = computed(() => !!props.item);
const heading = computed(() => {
  const names: Record<ItemKind, string> = {
    login: "Login",
    note: "Secure note",
    card: "Card",
    totp: "Authenticator",
  };
  return `${isEdit.value ? "Edit" : "New"} ${names[kind.value].toLowerCase()}`;
});

const folders = computed(() => {
  const set = new Set<string>();
  for (const i of vault.items) if (i.folder) set.add(i.folder);
  return [...set].sort();
});

/** Every editable value, to detect unsaved changes. */
function formValues() {
  return {
    title: title.value,
    username: username.value,
    password: password.value,
    url: url.value,
    cardholderName: cardholderName.value,
    cardNumber: cardNumber.value,
    cardExpiry: cardExpiry.value,
    cardCvc: cardCvc.value,
    notes: notes.value,
    tags: tagsText.value,
    folder: folder.value,
    favorite: favorite.value,
    // On a new item this only follows the kind picker.
    showTotp: !!props.item && showTotp.value,
    totpSecret: totpSecret.value,
    totpIssuer: totpIssuer.value,
    totpAccount: totpAccount.value,
    totpDigits: totpDigits.value,
    totpPeriod: totpPeriod.value,
    totpAlgorithm: totpAlgorithm.value,
    otpauthUri: otpauthUri.value,
  };
}

// A prefilled (generated) password is not saved yet, so it counts as a change.
const baseline = { ...formValues(), password: "", title: props.item?.title ?? "" };
const confirmDiscard = ref(false);
const dialog = ref<HTMLElement | null>(null);

function requestClose() {
  if (saving.value) return;
  const current = formValues();
  const dirty = (Object.keys(current) as (keyof typeof current)[]).some((k) => current[k] !== baseline[k]);
  if (dirty) confirmDiscard.value = true;
  else emit("cancel");
}

useDialog(dialog, { onEscape: requestClose });

const inputCls = "field";
const labelCls = "field-label";

onMounted(async () => {
  // Editing an existing item: load secrets on demand (the app redacts them
  // from list payloads).
  if (!props.item) return;
  try {
    const revealed = await vault.reveal(props.item.id);
    password.value = props.prefillPassword || (revealed.password ?? "");
    cardNumber.value = revealed.cardNumber ?? "";
    cardCvc.value = revealed.cardCvc ?? "";
    totpSecret.value = revealed.totpSecret ?? "";
    secretsLoaded.value = true;
    Object.assign(baseline, {
      password: revealed.password ?? "",
      cardNumber: cardNumber.value,
      cardCvc: cardCvc.value,
      totpSecret: totpSecret.value,
    });
  } catch (e) {
    error.value = `Stored secrets could not be loaded and will be left unchanged. ${vault.errMessage(e)}`;
  }
});

/** `undefined` preserves the stored value, an empty string clears it. */
function secretValue(value: string): string | undefined {
  if (secretsLoaded.value) return value;
  return value || undefined;
}

async function applyOtpauth() {
  error.value = "";
  try {
    const cfg = await vault.parseOtpauth(otpauthUri.value);
    totpSecret.value = cfg.secret;
    totpIssuer.value = cfg.issuer;
    totpAccount.value = cfg.account;
    totpDigits.value = cfg.digits;
    totpPeriod.value = cfg.period;
    totpAlgorithm.value = cfg.algorithm;
    if (!title.value && cfg.issuer) title.value = cfg.issuer;
    showTotp.value = true;
    toast("otpauth URI parsed", "success");
  } catch (e) {
    error.value = vault.errMessage(e);
  }
}

async function generatePassword() {
  password.value = await vault.generatePassword({
    length: 20,
    includeUppercase: true,
    includeLowercase: true,
    includeDigits: true,
    includeSymbols: true,
    excludeAmbiguous: false,
  });
}

async function save() {
  error.value = "";
  if (!title.value.trim()) {
    error.value = "Give this item a title.";
    return;
  }
  if (kind.value === "totp") showTotp.value = true;
  if (showTotp.value && !totpSecret.value.trim() && !props.item?.hasTotp) {
    error.value = "Enter the TOTP secret (or paste an otpauth:// URI).";
    return;
  }
  saving.value = true;
  try {
    const tags = tagsText.value
      .split(",")
      .map((t) => t.trim().toLowerCase())
      .filter(Boolean);

    const base: VaultItem = props.item
      ? { ...props.item }
      : {
          id: newId(),
          kind: kind.value,
          title: "",
          tags: [],
          favorite: false,
          hasPassword: false,
          hasTotp: false,
          createdAt: nowSeconds(),
          updatedAt: nowSeconds(),
        };

    const item: VaultItem = {
      ...base,
      kind: kind.value,
      title: title.value.trim(),
      username: username.value.trim() || undefined,
      url: url.value.trim() || undefined,
      notes: notes.value || undefined,
      tags,
      folder: folder.value.trim() || undefined,
      favorite: favorite.value,
      updatedAt: nowSeconds(),
      password: kind.value === "login" ? secretValue(password.value) : undefined,
      cardholderName: kind.value === "card" ? secretValue(cardholderName.value.trim()) : undefined,
      cardNumber: kind.value === "card" ? secretValue(cardNumber.value.trim()) : undefined,
      cardExpiry: kind.value === "card" ? cardExpiry.value.trim() || undefined : undefined,
      cardCvc: kind.value === "card" ? secretValue(cardCvc.value.trim()) : undefined,
    };

    if (kind.value === "totp" || showTotp.value) {
      item.totp = {
        secret: totpSecret.value.trim(),
        issuer: totpIssuer.value.trim(),
        account: totpAccount.value.trim(),
        digits: Number(totpDigits.value) || 6,
        period: Number(totpPeriod.value) || 30,
        algorithm: totpAlgorithm.value,
      };
      if (!item.totp.secret && props.item?.totp) {
        item.totp.secret = props.item.totp.secret;
      }
    } else {
      // Explicit removal: flag it so the backend clears the stored
      // secret instead of preserving it as a redacted save would.
      item.totp = undefined;
      item.hasTotp = false;
    }

    await vault.saveItem(item);
    emit("saved");
  } catch (e) {
    error.value = vault.errMessage(e);
  } finally {
    saving.value = false;
  }
}
</script>

<template>
  <Transition name="modal">
  <div class="fixed inset-0 z-50 flex items-end justify-center bg-black/60 backdrop-blur-sm sm:items-center sm:p-4" @click.self="requestClose">
    <div
      ref="dialog"
      role="dialog"
      aria-modal="true"
      aria-labelledby="editor-title"
      class="modal-card flex max-h-[94dvh] w-full max-w-xl flex-col overflow-hidden rounded-t-2xl border border-line-2 bg-panel shadow-pop sm:rounded-2xl">
      <div class="flex items-center justify-between border-b border-line px-5 py-4">
        <h2 id="editor-title" class="text-base font-semibold text-zinc-50">{{ heading }}</h2>
        <button class="icon-btn" @click="requestClose" aria-label="Close">
          <X class="h-5 w-5" />
        </button>
      </div>

      <form class="flex-1 space-y-4 overflow-y-auto px-5 py-4" @submit.prevent="save">
        <p v-if="error" class="alert-error">{{ error }}</p>

        <!-- Kind selector for new items -->
        <div v-if="!isEdit" class="segmented grid-cols-4">
          <button
            v-for="k in (['login', 'note', 'card', 'totp'] as ItemKind[])"
            :key="k"
            type="button"
            class="segment text-xs capitalize"
            :class="{ 'segment-active': kind === k }"
            @click="kind = k; if (k === 'totp') showTotp = true"
          >
            {{ k === 'totp' ? '2FA' : k }}
          </button>
        </div>

        <div>
          <label :class="labelCls" for="item-title">Title *</label>
          <input id="item-title" v-model="title" :class="inputCls" placeholder="e.g. GitHub" autocomplete="off" />
        </div>

        <template v-if="kind === 'login'">
          <div>
            <label :class="labelCls">Username / email</label>
            <input v-model="username" :class="inputCls" placeholder="you@example.com" autocomplete="username" />
          </div>
          <PasswordField v-model="password" label="Password" placeholder="Password" autocomplete="new-password" show-generate @generate="generatePassword" />
          <StrengthMeter :password="password" />
          <div>
            <label :class="labelCls">Website</label>
            <input v-model="url" :class="inputCls" placeholder="https://example.com" autocomplete="off" inputmode="url" />
          </div>
        </template>

        <template v-if="kind === 'card'">
          <div>
            <label :class="labelCls">Cardholder name</label>
            <input v-model="cardholderName" :class="inputCls" autocomplete="off" />
          </div>
          <div>
            <label :class="labelCls">Card number</label>
            <input v-model="cardNumber" :class="inputCls + ' font-mono'" placeholder="1234 5678 9012 3456" autocomplete="off" inputmode="numeric" />
          </div>
          <div class="grid grid-cols-2 gap-3">
            <div>
              <label :class="labelCls">Expiry</label>
              <input v-model="cardExpiry" :class="inputCls" placeholder="MM/YY" autocomplete="off" />
            </div>
            <div>
              <label :class="labelCls">CVC</label>
              <input v-model="cardCvc" :class="inputCls + ' font-mono'" placeholder="123" autocomplete="off" inputmode="numeric" />
            </div>
          </div>
        </template>

        <div>
          <label :class="labelCls">Notes</label>
          <textarea v-model="notes" :class="inputCls + ' min-h-24 resize-y'" placeholder="Private notes…" />
        </div>

        <!-- TOTP / 2FA section -->
        <div v-if="kind !== 'note' && kind !== 'card'" class="rounded-xl border border-line bg-panel-2/60 p-4">
          <div class="flex items-center justify-between">
            <span class="flex items-center gap-2 text-sm font-medium text-zinc-200">
              <ShieldCheck class="h-4 w-4 text-accent-2" /> Two-factor authentication (TOTP)
            </span>
            <Switch v-model="showTotp" label="Link a 2FA code" />
          </div>

          <div v-if="showTotp" class="mt-4 space-y-3">
            <div>
              <label :class="labelCls">Paste otpauth:// URI</label>
              <div class="flex gap-2">
                <input v-model="otpauthUri" :class="inputCls + ' field-mono text-xs'" placeholder="otpauth://totp/Issuer:account?secret=…" />
                <button type="button" class="btn btn-secondary btn-sm shrink-0" @click="applyOtpauth">Parse</button>
              </div>
              <p class="field-hint">Or scan the site QR code and paste the link.</p>
            </div>
            <div>
              <label :class="labelCls">Secret key (base32)</label>
              <div class="relative">
                <input v-model="totpSecret" :class="inputCls + ' field-mono pr-10 text-xs'" placeholder="JBSWY3DPEHPK3PXP" autocomplete="off" />
                <button v-if="totpSecret" type="button" class="icon-btn absolute inset-y-0 right-1.5 my-auto h-fit" title="Copy" @click="copyText(totpSecret, 'Copied')">
                  <KeyRound class="h-4 w-4" />
                </button>
              </div>
            </div>
            <div class="grid grid-cols-2 gap-3">
              <div>
                <label :class="labelCls">Issuer</label>
                <input v-model="totpIssuer" :class="inputCls" placeholder="GitHub" />
              </div>
              <div>
                <label :class="labelCls">Account</label>
                <input v-model="totpAccount" :class="inputCls" placeholder="you@example.com" />
              </div>
            </div>
            <div class="grid grid-cols-2 gap-3 sm:grid-cols-3">
              <div>
                <label :class="labelCls">Digits</label>
                <select v-model.number="totpDigits" :class="inputCls + ' select'">
                  <option :value="6">6</option>
                  <option :value="7">7</option>
                  <option :value="8">8</option>
                </select>
              </div>
              <div>
                <label :class="labelCls">Period (s)</label>
                <input v-model.number="totpPeriod" :class="inputCls" type="number" min="15" max="120" />
              </div>
              <div>
                <label :class="labelCls">Algorithm</label>
                <select v-model="totpAlgorithm" :class="inputCls + ' select'">
                  <option value="SHA1">SHA-1</option>
                  <option value="SHA256">SHA-256</option>
                  <option value="SHA512">SHA-512</option>
                </select>
              </div>
            </div>
          </div>
        </div>

        <div class="grid grid-cols-2 gap-3">
          <div>
            <label :class="labelCls">Folder</label>
            <input v-model="folder" :class="inputCls" placeholder="Personal" list="clauth-folders" />
            <datalist id="clauth-folders">
              <option v-for="f in folders" :key="f" :value="f" />
            </datalist>
          </div>
          <div>
            <label :class="labelCls">Tags (comma separated)</label>
            <input v-model="tagsText" :class="inputCls" placeholder="work, important" />
          </div>
        </div>

        <label class="flex cursor-pointer items-center gap-2.5 text-sm text-zinc-300">
          <input v-model="favorite" type="checkbox" class="checkbox" />
          <Link2 class="h-4 w-4 text-zinc-500" /> Favorite
        </label>
      </form>

      <div class="flex items-center justify-end gap-2 border-t border-line px-5 py-4">
        <button type="button" class="btn btn-secondary" @click="requestClose">Cancel</button>
        <button
          type="button"
          class="btn btn-primary"
          :disabled="saving"
          @click="save"
        >
          {{ saving ? "Saving…" : "Save" }}
        </button>
      </div>
    </div>
  </div>
  </Transition>

  <ConfirmDialog
    v-if="confirmDiscard"
    title="Discard changes?"
    message="Your unsaved changes will be lost."
    confirm-label="Discard"
    @confirm="emit('cancel')"
    @cancel="confirmDiscard = false"
  />
</template>
