<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { X, Link2, ShieldCheck, KeyRound } from "lucide-vue-next";
import PasswordField from "./PasswordField.vue";
import { useVaultStore, newId, nowSeconds } from "@/stores/vault";
import { copyText } from "@/lib/clipboard";
import { toast } from "@/lib/toast";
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
const cardNumber = ref("");
const cardExpiry = ref(props.item?.cardExpiry ?? "");
const cardCvc = ref("");
const notes = ref(props.item?.notes ?? "");
const tagsText = ref((props.item?.tags ?? []).join(", "));
const folder = ref(props.item?.folder ?? "");
const favorite = ref(props.item?.favorite ?? false);
const saving = ref(false);
const error = ref("");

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

const inputCls =
  "w-full rounded-lg border border-line bg-panel-2 px-3 py-2.5 text-sm text-zinc-100 placeholder:text-zinc-600 focus:border-accent focus:outline-none";
const labelCls = "mb-1.5 block text-xs font-medium uppercase tracking-wide text-zinc-400";

onMounted(async () => {
  // Editing an existing item: load secrets on demand (Tauri redacts them
  // from list payloads). In demo mode they are already on the object.
  if (props.item) {
    if (props.item.password === undefined && (props.item.hasPassword || props.item.hasTotp)) {
      try {
        const revealed = await vault.reveal(props.item.id);
        password.value = revealed.password ?? "";
        cardNumber.value = revealed.cardNumber ?? "";
        cardCvc.value = revealed.cardCvc ?? "";
        totpSecret.value = revealed.totpSecret ?? "";
      } catch {
        /* leave blank; backend preserves stored secrets on save */
      }
    } else {
      password.value = props.item.password ?? "";
      cardNumber.value = props.item.cardNumber ?? "";
      cardCvc.value = props.item.cardCvc ?? "";
      totpSecret.value = props.item.totp?.secret ?? "";
    }
    if (kind.value === "card") {
      cardNumber.value = cardNumber.value || props.item.cardNumber || "";
    }
  }
  if (props.item?.kind === "card") {
    cardNumber.value = cardNumber.value || props.item.cardNumber || "";
  }
});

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
      // Secrets: only send when the user actually has a value loaded.
      // Undefined tells the backend "preserve what's stored".
      password:
        kind.value === "login"
          ? password.value === "" && !props.item?.hasPassword
            ? ""
            : password.value || undefined
          : undefined,
      cardNumber: kind.value === "card" ? cardNumber.value.trim() || undefined : undefined,
      cardExpiry: kind.value === "card" ? cardExpiry.value.trim() || undefined : undefined,
      cardCvc: kind.value === "card" ? cardCvc.value.trim() || undefined : undefined,
    };

    if (kind.value === "login" && password.value === "" && props.item?.hasPassword) {
      // Revealed password was cleared by user: respect explicit clear only
      // if they typed then erased — indistinguishable from "reveal failed".
      // Keep undefined (preserve) to avoid accidental secret loss.
      item.password = undefined;
    }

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
      item.totp = undefined;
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
  <div class="fixed inset-0 z-50 flex items-end justify-center bg-black/60 backdrop-blur-sm sm:items-center sm:p-4" @click.self="emit('cancel')">
    <div class="anim-pop flex max-h-[94dvh] w-full max-w-xl flex-col overflow-hidden rounded-t-2xl border border-line-2 bg-panel shadow-2xl shadow-black/60 sm:rounded-2xl">
      <div class="flex items-center justify-between border-b border-line px-5 py-4">
        <h2 class="text-base font-semibold text-zinc-50">{{ heading }}</h2>
        <button class="rounded-lg p-1.5 text-zinc-500 hover:bg-panel-3 hover:text-zinc-200" @click="emit('cancel')" aria-label="Close">
          <X class="h-5 w-5" />
        </button>
      </div>

      <form class="flex-1 space-y-4 overflow-y-auto px-5 py-4" @submit.prevent="save">
        <p v-if="error" class="rounded-lg border border-rose2/30 bg-rose2/10 px-3 py-2.5 text-sm text-rose2">{{ error }}</p>

        <!-- Kind selector for new items -->
        <div v-if="!isEdit" class="grid grid-cols-4 gap-1 rounded-xl border border-line bg-panel-2 p-1">
          <button
            v-for="k in (['login', 'note', 'card', 'totp'] as ItemKind[])"
            :key="k"
            type="button"
            class="rounded-lg px-2 py-2 text-xs font-medium capitalize transition"
            :class="kind === k ? 'bg-accent text-white shadow' : 'text-zinc-400 hover:text-zinc-100'"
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
          <div>
            <label :class="labelCls">Website</label>
            <input v-model="url" :class="inputCls" placeholder="https://example.com" autocomplete="off" inputmode="url" />
          </div>
        </template>

        <template v-if="kind === 'card'">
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
          <textarea v-model="notes" :class="inputCls + ' min-h-24 resize-y'" placeholder="Anything else worth remembering…" />
        </div>

        <!-- TOTP / 2FA section -->
        <div v-if="kind !== 'note' && kind !== 'card'" class="rounded-xl border border-line bg-panel-2/60 p-4">
          <div class="flex items-center justify-between">
            <span class="flex items-center gap-2 text-sm font-medium text-zinc-200">
              <ShieldCheck class="h-4 w-4 text-accent-2" /> Two-factor authentication (TOTP)
            </span>
            <button
              type="button"
              class="relative h-6 w-11 rounded-full transition-colors"
              :class="showTotp ? 'bg-accent' : 'bg-panel-3'"
              role="switch"
              :aria-checked="showTotp"
              @click="showTotp = !showTotp"
            >
              <span class="absolute top-0.5 h-5 w-5 rounded-full bg-white shadow transition-all" :class="showTotp ? 'left-[22px]' : 'left-0.5'" />
            </button>
          </div>

          <div v-if="showTotp" class="mt-4 space-y-3">
            <div>
              <label :class="labelCls">Paste otpauth:// URI</label>
              <div class="flex gap-2">
                <input v-model="otpauthUri" :class="inputCls + ' font-mono text-xs'" placeholder="otpauth://totp/Issuer:account?secret=…" />
                <button type="button" class="shrink-0 rounded-lg border border-line-2 bg-panel-3 px-3 text-sm text-zinc-200 hover:border-accent" @click="applyOtpauth">Parse</button>
              </div>
              <p class="mt-1.5 text-xs text-zinc-500">From most authenticator apps: “Add account → Enter setup key”, or scan their QR with any scanner and paste the otpauth link.</p>
            </div>
            <div>
              <label :class="labelCls">Secret key (base32)</label>
              <div class="relative">
                <input v-model="totpSecret" :class="inputCls + ' pr-10 font-mono text-xs'" placeholder="JBSWY3DPEHPK3PXP" autocomplete="off" />
                <button v-if="totpSecret" type="button" class="absolute inset-y-0 right-2 flex items-center text-zinc-500 hover:text-zinc-200" title="Copy secret" @click="copyText(totpSecret, 'Secret copied')">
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
            <div class="grid grid-cols-3 gap-3">
              <div>
                <label :class="labelCls">Digits</label>
                <select v-model.number="totpDigits" :class="inputCls">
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
                <select v-model="totpAlgorithm" :class="inputCls">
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
          <input v-model="favorite" type="checkbox" class="h-4 w-4 rounded accent-[#6e6bf2]" />
          <Link2 class="h-4 w-4 text-zinc-500" /> Favorite
        </label>
      </form>

      <div class="flex items-center justify-end gap-2 border-t border-line px-5 py-4">
        <button type="button" class="rounded-lg border border-line-2 px-4 py-2.5 text-sm text-zinc-300 hover:bg-panel-3" @click="emit('cancel')">Cancel</button>
        <button
          type="button"
          class="rounded-lg bg-accent px-5 py-2.5 text-sm font-medium text-white shadow hover:bg-accent-2 disabled:opacity-50"
          :disabled="saving"
          @click="save"
        >
          {{ saving ? "Saving…" : "Save item" }}
        </button>
      </div>
    </div>
  </div>
</template>
