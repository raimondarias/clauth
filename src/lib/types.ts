export type ItemKind = "login" | "note" | "card" | "totp";

export type TotpAlgorithm = "SHA1" | "SHA256" | "SHA512";

export interface TotpConfig {
  secret: string;
  issuer: string;
  account: string;
  digits: number;
  period: number;
  algorithm: TotpAlgorithm;
}

/**
 * Frontend vault item. In Tauri mode secret fields arrive redacted
 * (undefined) with hasPassword/hasTotp flags instead; in browser demo
 * mode they hold the (sample) plaintext values.
 * An explicit empty string means "user cleared this field" on save.
 */
export interface VaultItem {
  id: string;
  kind: ItemKind;
  title: string;
  username?: string;
  password?: string;
  url?: string;
  cardholderName?: string;
  cardNumber?: string;
  cardExpiry?: string;
  cardCvc?: string;
  notes?: string;
  tags: string[];
  folder?: string;
  favorite: boolean;
  /** Kept at the top of lists. */
  pinned?: boolean;
  deletedAt?: number;
  totp?: TotpConfig;
  hasPassword: boolean;
  hasTotp: boolean;
  createdAt: number;
  updatedAt: number;
}

/** Appearance of a group. Items join it through `VaultItem.folder`. */
export interface Group {
  name: string;
  color: string;
  icon: string;
}

export interface VaultStatus {
  exists: boolean;
  unlocked: boolean;
  needsNewPassword: boolean;
  revision: number | null;
}

export interface RevealResult {
  password?: string;
  cardNumber?: string;
  cardCvc?: string;
  totpSecret?: string;
}

export interface TotpNow {
  code: string;
  remainingSecs: number;
  period: number;
  digits: number;
}

export interface PasswordOptions {
  length: number;
  includeUppercase: boolean;
  includeLowercase: boolean;
  includeDigits: boolean;
  includeSymbols: boolean;
  excludeAmbiguous: boolean;
}

export interface BiometricStatus {
  /** "Touch ID", "Windows Hello" or "Biometrics". */
  name: string;
  available: boolean;
  enabled: boolean;
}

/** Item ids only; password material never leaves the backend. */
export interface HealthReport {
  /** Logins that were checked. */
  checked: number;
  weak: string[];
  /** Each inner list shares one password. */
  reused: string[][];
}

export interface AutoBackupStatus {
  folder: string | null;
  /** Unix seconds. */
  last_success: number | null;
  last_error: string | null;
}

export interface PairRequest {
  browser: string;
  code: string;
}

export interface ExtensionStatus {
  browsers: string[];
  pending: PairRequest | null;
  /** Paired browsers may search and copy from the whole vault. */
  fullAccess: boolean;
}

export interface GoogleStatus {
  /** False when the build has no Google credentials. */
  configured: boolean;
  email: string | null;
  /** Unix seconds. */
  last_success: number | null;
  last_error: string | null;
  syncing: boolean;
}

export interface DriveBackup {
  id: string;
  name: string;
  /** RFC 3339. */
  modified_time: string;
}

export interface DriveRestoreList {
  email: string;
  backups: DriveBackup[];
}
