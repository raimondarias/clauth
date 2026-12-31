import { invoke } from "@tauri-apps/api/core";
import type {
  AutoBackupStatus,
  BiometricStatus,
  DriveRestoreList,
  GoogleStatus,
  ExtensionStatus,
  Group,
  HealthReport,
  PasswordOptions,
  RevealResult,
  TotpConfig,
  TotpNow,
  VaultItem,
  VaultStatus,
} from "./types";

export const isTauri =
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

/** Phones and tablets have no tray, global shortcut or browser extension. */
export const isMobile = typeof navigator !== "undefined" && /Android|iPhone|iPad|iPod/.test(navigator.userAgent);

// ---------- snake_case mapping for the Rust commands ----------

interface RustTotp {
  secret: string;
  issuer: string;
  account: string;
  digits: number;
  period: number;
  algorithm: string;
}

interface RustItem {
  id: string;
  kind: string;
  title: string;
  username?: string;
  password?: string;
  url?: string;
  cardholder_name?: string;
  card_number?: string;
  card_expiry?: string;
  card_cvc?: string;
  notes?: string;
  tags: string[];
  folder?: string;
  favorite: boolean;
  pinned?: boolean;
  deleted_at?: number;
  totp?: RustTotp;
  has_password?: boolean;
  has_totp?: boolean;
  created_at: number;
  updated_at: number;
}

function toFrontend(item: RustItem): VaultItem {
  return {
    id: item.id,
    kind: item.kind as VaultItem["kind"],
    title: item.title,
    username: item.username,
    password: item.password,
    url: item.url,
    cardholderName: item.cardholder_name,
    cardNumber: item.card_number,
    cardExpiry: item.card_expiry,
    cardCvc: item.card_cvc,
    notes: item.notes,
    tags: item.tags ?? [],
    folder: item.folder,
    favorite: item.favorite,
    pinned: item.pinned,
    deletedAt: item.deleted_at,
    totp: item.totp
      ? {
          secret: item.totp.secret,
          issuer: item.totp.issuer,
          account: item.totp.account,
          digits: item.totp.digits,
          period: item.totp.period,
          algorithm: item.totp.algorithm as TotpConfig["algorithm"],
        }
      : undefined,
    hasPassword: item.has_password ?? (!!item.password || !!item.card_number),
    hasTotp: item.has_totp ?? !!item.totp?.secret,
    createdAt: item.created_at,
    updatedAt: item.updated_at,
  };
}

function toRust(item: VaultItem): RustItem {
  const rust: RustItem = {
    id: item.id,
    kind: item.kind,
    title: item.title,
    username: item.username,
    // undefined = redacted on backend (preserve stored secret);
    // ""      = user explicitly cleared the field.
    password: item.password,
    url: item.url,
    cardholder_name: item.cardholderName,
    card_number: item.cardNumber,
    card_expiry: item.cardExpiry,
    card_cvc: item.cardCvc,
    notes: item.notes,
    tags: item.tags,
    folder: item.folder,
    favorite: item.favorite,
    pinned: item.pinned ?? false,
    deleted_at: item.deletedAt,
    totp: item.totp
      ? {
          secret: item.totp.secret,
          issuer: item.totp.issuer,
          account: item.totp.account,
          digits: item.totp.digits,
          period: item.totp.period,
          algorithm: item.totp.algorithm,
        }
      : undefined,
    has_password: item.hasPassword,
    has_totp: item.hasTotp,
    created_at: item.createdAt,
    updated_at: item.updatedAt,
  };
  return rust;
}

// ---------- Tauri commands ----------

export async function tauriStatus(): Promise<VaultStatus> {
  const s = await invoke<{ exists: boolean; unlocked: boolean; needs_new_password: boolean; revision: number | null }>(
    "vault_status",
  );
  return { exists: s.exists, unlocked: s.unlocked, needsNewPassword: s.needs_new_password, revision: s.revision };
}

export async function tauriCreate(password: string): Promise<string> {
  const r = await invoke<{ recovery_code: string }>("vault_create", { password });
  return r.recovery_code;
}

export async function tauriUnlock(password: string): Promise<void> {
  await invoke("vault_unlock", { password });
}

export async function tauriUnlockRecovery(code: string): Promise<void> {
  await invoke("vault_unlock_recovery", { recoveryCode: code });
}

export async function tauriSetPassword(currentPassword: string | null, newPassword: string): Promise<void> {
  await invoke("vault_set_password", { currentPassword, newPassword });
}

export async function tauriNewRecoveryCode(password: string): Promise<string> {
  const r = await invoke<{ recovery_code: string }>("vault_new_recovery_code", { password });
  return r.recovery_code;
}

export async function tauriSaveRecoveryCode(destination: string, recoveryCode: string): Promise<void> {
  await invoke("recovery_code_save", { destination, recoveryCode });
}

export async function tauriClipboardCopy(text: string, clearAfterSecs: number): Promise<void> {
  await invoke("clipboard_copy", { text, clearAfterSecs });
}

export async function tauriLock(): Promise<void> {
  await invoke("vault_lock");
}

export async function tauriGetData(): Promise<{ items: VaultItem[]; groups: Group[] }> {
  const data = await invoke<{ version: number; items: RustItem[]; groups?: Group[] }>("vault_get");
  return { items: data.items.map(toFrontend), groups: data.groups ?? [] };
}

export async function tauriSaveData(items: VaultItem[], groups: Group[]): Promise<number> {
  return invoke<number>("vault_save", {
    data: { version: 1, items: items.map(toRust), groups },
  });
}

export async function tauriReveal(id: string): Promise<RevealResult> {
  const r = await invoke<{
    password?: string;
    card_number?: string;
    card_cvc?: string;
    totp_secret?: string;
  }>("vault_reveal", { id });
  return {
    password: r.password,
    cardNumber: r.card_number,
    cardCvc: r.card_cvc,
    totpSecret: r.totp_secret,
  };
}

export async function tauriTotpNow(id: string): Promise<TotpNow> {
  const { remaining_secs, ...rest } = await invoke<Omit<TotpNow, "remainingSecs"> & { remaining_secs: number }>("totp_now", { id });
  return { ...rest, remainingSecs: remaining_secs };
}

export async function tauriParseOtpauth(uri: string): Promise<TotpConfig> {
  const c = await invoke<RustTotp>("totp_parse_uri", { uri });
  return {
    secret: c.secret,
    issuer: c.issuer,
    account: c.account,
    digits: c.digits,
    period: c.period,
    algorithm: c.algorithm as TotpConfig["algorithm"],
  };
}

export async function tauriGeneratePassword(opts: PasswordOptions): Promise<string> {
  return invoke<string>("password_generate", {
    options: {
      length: opts.length,
      include_uppercase: opts.includeUppercase,
      include_lowercase: opts.includeLowercase,
      include_digits: opts.includeDigits,
      include_symbols: opts.includeSymbols,
      exclude_ambiguous: opts.excludeAmbiguous,
    },
  });
}

export async function tauriGeneratePassphrase(words: number, separator: string): Promise<string> {
  return invoke<string>("passphrase_generate", { words, separator });
}

export async function tauriEntropy(password: string): Promise<number> {
  return invoke<number>("password_entropy", { password });
}

export async function tauriExportBackup(destination: string): Promise<void> {
  await invoke("vault_export_backup", { destination });
}

export async function tauriImportBackup(source: string): Promise<number> {
  return invoke<number>("vault_import_backup", { source });
}

export async function tauriAppInfo(): Promise<{ version: string; platform: string }> {
  return invoke("app_info");
}

export interface ImportResult {
  added: number;
  skipped: number;
  warnings: string[];
  revision: number;
}

export async function tauriImportFile(source: string, passphrase?: string): Promise<ImportResult> {
  return invoke<ImportResult>("import_file", { source, passphrase: passphrase ?? null });
}

export async function tauriImportTotpText(text: string): Promise<ImportResult> {
  return invoke<ImportResult>("import_totp_text_cmd", { text });
}

export async function tauriBiometricStatus(): Promise<BiometricStatus> {
  return invoke<BiometricStatus>("biometric_status");
}

export async function tauriBiometricEnable(password: string): Promise<void> {
  await invoke("biometric_enable", { password });
}

export async function tauriBiometricDisable(): Promise<void> {
  await invoke("biometric_disable");
}

export async function tauriUnlockBiometric(): Promise<void> {
  await invoke("vault_unlock_biometric");
}

export async function tauriPasswordHealth(): Promise<HealthReport> {
  return invoke<HealthReport>("password_health");
}

export async function tauriAutoBackupStatus(): Promise<AutoBackupStatus> {
  return invoke<AutoBackupStatus>("auto_backup_status");
}

export async function tauriAutoBackupSet(folder: string | null): Promise<AutoBackupStatus> {
  return invoke<AutoBackupStatus>("auto_backup_set", { folder });
}

export type GoogleAction = "google_status" | "google_connect" | "google_disconnect" | "google_backup_now";

export async function tauriGoogle(action: GoogleAction): Promise<GoogleStatus> {
  return invoke<GoogleStatus>(action);
}

export async function tauriGoogleCancel(): Promise<void> {
  await invoke("google_cancel");
}

export async function tauriGoogleRestoreList(): Promise<DriveRestoreList> {
  return invoke<DriveRestoreList>("google_restore_list");
}

export async function tauriGoogleRestore(id: string): Promise<void> {
  await invoke("google_restore", { id });
}

export type ExportFormat = "csv" | "pgp";

export async function tauriExportPlain(args: {
  destination: string;
  format: ExportFormat;
  password: string;
  passphrase: string | null;
}): Promise<void> {
  await invoke("vault_export_plain", args);
}

export interface AvailableUpdate {
  version: string;
  notes: string | null;
}

export async function tauriUpdateCheck(): Promise<AvailableUpdate | null> {
  return invoke<AvailableUpdate | null>("update_check");
}

export async function tauriUpdateInstall(): Promise<void> {
  await invoke("update_install");
}

export interface PinStatus {
  /** A PIN is set; only known while unlocked. */
  enabled: boolean;
  /** The PIN can open the vault right now. */
  ready: boolean;
}

export async function tauriPinStatus(): Promise<PinStatus> {
  return invoke<PinStatus>("pin_status");
}

export async function tauriPinSet(password: string, pin: string | null): Promise<void> {
  await invoke("pin_set", { password, pin });
}

export async function tauriUnlockPin(pin: string): Promise<void> {
  await invoke("vault_unlock_pin", { pin });
}

export async function tauriSetCloseToTray(enabled: boolean): Promise<void> {
  await invoke("set_close_to_tray", { enabled });
}

export async function tauriExtensionStatus(): Promise<ExtensionStatus> {
  return invoke<ExtensionStatus>("extension_status");
}

export async function tauriExtensionConnect(): Promise<string[]> {
  return invoke<string[]>("extension_connect");
}

export async function tauriExtensionSetFullAccess(enabled: boolean): Promise<void> {
  await invoke("extension_set_full_access", { enabled });
}

export async function tauriExtensionDisconnect(): Promise<void> {
  await invoke("extension_disconnect");
}

export async function tauriExtensionPairDecide(code: string, allow: boolean): Promise<void> {
  await invoke("extension_pair_decide", { code, allow });
}
