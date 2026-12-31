import { translate, formatNumber } from "./i18n";

/** Exact English error strings returned by the Rust backend. */
const EXACT: Record<string, string> = {
  "Invalid master password, or the vault file is corrupted.": "errors.invalidCredentialsOrCorrupt",
  "invalid credentials or corrupted vault": "errors.invalidCredentialsOrCorrupt",
  "vault is locked": "errors.vaultLocked",
  "a vault already exists on this device": "errors.vaultAlreadyExists",
  "Master password is incorrect.": "errors.masterPasswordIncorrect",
  "Current master password is incorrect.": "errors.currentMasterPasswordIncorrect",
  "Wrong master password.": "errors.wrongMasterPassword",
  "not a recovery code": "errors.notRecoveryCode",
  "item not found": "errors.itemNotFound",
  "item has no TOTP configuration": "errors.itemNoTotp",
  "No TOTP configuration": "errors.itemNoTotp",
  "internal state lock poisoned": "errors.internalState",
  "Use your master password.": "errors.useMasterPassword",
  "Too many wrong PINs. Use your master password.": "errors.tooManyWrongPins",
  "The PIN must be 4 to 8 digits.": "errors.pinFormat",
  "file is not a text CSV": "errors.notTextCsv",
  "file is too large to import": "errors.fileTooLarge",
  "not a supported Clauth backup file": "errors.unsupportedClauthBackup",
  "not a supported Clauth backup": "errors.unsupportedClauthBackup",
  "that file is not a Clauth backup": "errors.notAClauthBackup",
  "biometric unlock is not available on this device": "errors.biometricUnavailable",
  "biometric check was cancelled": "errors.biometricCancelled",
  "biometric check failed": "errors.biometricFailed",
  "biometric unlock is not set up": "errors.biometricNotSetUp",
  "biometric unlock data is damaged": "errors.biometricDataDamaged",
  "Biometric unlock no longer matches this vault. Use your master password.": "errors.biometricMismatch",
  "choose an existing folder": "errors.chooseExistingFolder",
  "the backup folder is not available": "errors.backupFolderUnavailable",
  "this build has no Google credentials": "errors.googleNoCredentials",
  "no secure random source": "errors.noSecureRandom",
  "sign-in was cancelled": "errors.googleSignInCancelled",
  "sign-in was not completed": "errors.googleSignInIncomplete",
  "sign-in timed out": "errors.googleSignInTimedOut",
  "Could not reach Google. Check your connection.": "errors.googleUnreachable",
  "Google sign-in expired. Disconnect and connect again.": "errors.googleExpired",
  "unexpected answer from Google": "errors.googleUnexpected",
  "Clauth needs the Drive permission to save backups. Try again and allow it.": "errors.googleDrivePermission",
  "Google did not allow offline access": "errors.googleOfflineDenied",
  "could not read the account": "errors.googleAccountRead",
  "a sign-in is already open in your browser": "errors.googleSignInOpen",
  "Google is not connected": "errors.googleNotConnected",
  "Google Drive refused access. Check that the Drive API is enabled and your Drive is not full.": "errors.googleDriveRefused",
  "unexpected answer from Drive": "errors.driveUnexpected",
  "Could not check for updates. Try again later.": "errors.updateCheckFailed",
  "Clauth is already up to date.": "errors.updateUpToDate",
  "this pairing request has expired": "errors.pairingExpired",
  "no home directory": "errors.noHomeDirectory",
  "no data directory": "errors.noDataDirectory",
  "vault path not initialised": "errors.vaultPathNotInitialised",
  "enter your current master password": "errors.enterCurrentPassword",
  "sign in with Google first": "errors.signInWithGoogleFirst",
  "invalid backup identifier": "errors.invalidBackupId",
  "this export is PGP-encrypted — enter the export passphrase": "errors.pgpEncrypted",
  "could not decrypt PGP export: wrong passphrase?": "errors.pgpWrongPassphrase",
  "decrypted PGP export could not be read": "errors.pgpUnreadable",
  "could not read PGP message": "errors.pgpReadMessage",
  "decrypted PGP export is empty": "errors.pgpEmpty",
  "decrypted export is not UTF-8": "errors.decryptedNotUtf8",
  "export entry is too large": "errors.exportEntryTooLarge",
  "export is too large": "errors.exportTooLarge",
  "no Proton Pass/data.json or data.pgp found in archive": "errors.protonMissingData",
  "not a Proton Pass export (no vaults)": "errors.notProtonExport",
  "migration URI has no data parameter": "errors.migrationNoData",
  "migration data is not valid base64": "errors.migrationNotBase64",
  "no accounts found in migration data": "errors.noAccountsInMigration",
  "migration account has no secret": "errors.migrationAccountNoSecret",
  "Migration account has no secret": "errors.migrationAccountNoSecret",
  "truncated migration data": "errors.truncatedMigration",
  "unsupported protobuf wire type": "errors.unsupportedProtobuf",
  "Unsupported protobuf wire type": "errors.unsupportedProtobuf",
  "invalid varint in migration data": "errors.invalidVarint",
  "Invalid varint in migration data": "errors.invalidVarint",
  "encryption failed": "errors.encryptionFailed",
  "set a new master password before saving (recovery unlock)": "errors.setNewPasswordBeforeSaving",
  "set a new master password first": "errors.setNewPasswordFirst",
  "password must not be empty": "errors.passwordEmpty",
  "TOTP secret is empty": "errors.totpSecretEmpty",
  "digits must be between 6 and 10": "errors.totpDigitsRange",
  "invalid key length": "errors.invalidKeyLength",
  "period must not be zero": "errors.totpPeriodZero",
  "only totp/hotp otpauth URIs are supported": "errors.totpOnlySupported",
  "Only totp/hotp URIs are supported": "errors.totpOnlySupported",
  "unsupported algorithm in otpauth URI": "errors.totpUnsupportedAlgorithm",
  "otpauth URI has no secret": "errors.totpNoSecret",
  "invalid digits in otpauth URI": "errors.totpInvalidDigits",
  "invalid period in otpauth URI": "errors.totpInvalidPeriod",
  "not an otpauth:// URI": "errors.notOtpauthUri",
  "Not an otpauth:// URI": "errors.notOtpauthUri",
  "malformed otpauth URI": "errors.malformedOtpauth",
  "Malformed otpauth URI": "errors.malformedOtpauth",
  "invalid base32 character in TOTP secret": "errors.invalidBase32",
  "Invalid base32 character in TOTP secret": "errors.invalidBase32",
  "could not encrypt the export": "errors.couldNotEncryptExport",
};

const PATTERNS: Array<{ re: RegExp; build: (m: RegExpMatchArray, translateInner: (s: string) => string) => string }> = [
  {
    re: /^Use at least (\d+) characters for your master password\.$/,
    build: (m) => translate("errors.masterPasswordTooShort", { count: formatNumber(Number(m[1])) }),
  },
  {
    re: /^Use at least (\d+) characters for the passphrase\.$/,
    build: (m) => translate("errors.passphraseTooShort", { count: formatNumber(Number(m[1])) }),
  },
  {
    re: /^Wrong PIN\. (\d+) (?:try|tries) left\.$/,
    build: (m) => translate("errors.wrongPin", { count: formatNumber(Number(m[1])) }, Number(m[1])),
  },
  {
    re: /^Google refused the sign-in \((\d+)\)$/,
    build: (m) => translate("errors.googleRefused", { status: formatNumber(Number(m[1])) }),
  },
  {
    re: /^Google Drive error \((\d+)\)$/,
    build: (m) => translate("errors.googleDriveError", { status: formatNumber(Number(m[1])) }),
  },
  {
    re: /^not a Clauth backup file: ([\s\S]+)$/,
    build: (m) => translate("errors.notAClauthBackupFile", { error: m[1] }),
  },
  {
    re: /^could not read vault file: ([\s\S]+)$/,
    build: (m) => translate("errors.couldNotReadVaultFile", { error: m[1] }),
  },
  {
    re: /^vault file is corrupted: ([\s\S]+)$/,
    build: (m) => translate("errors.vaultFileCorrupted", { error: m[1] }),
  },
  {
    re: /^could not serialize vault: ([\s\S]+)$/,
    build: (m) => translate("errors.couldNotSerializeVault", { error: m[1] }),
  },
  {
    re: /^could not read vault: ([\s\S]+)$/,
    build: (m) => translate("errors.couldNotReadVault", { error: m[1] }),
  },
  {
    re: /^could not keep the previous vault: ([\s\S]+)$/,
    build: (m) => translate("errors.couldNotKeepPreviousVault", { error: m[1] }),
  },
  {
    re: /^could not write vault: ([\s\S]+)$/,
    build: (m) => translate("errors.couldNotWriteVault", { error: m[1] }),
  },
  {
    re: /^saved, but the old copy could not be replaced: ([\s\S]+)$/,
    build: (m) => translate("errors.couldNotReplaceOldCopy", { error: m[1] }),
  },
  {
    re: /^could not write backup file: ([\s\S]+)$/,
    build: (m) => translate("errors.couldNotWriteBackupFile", { error: m[1] }),
  },
  {
    re: /^could not preserve the current vault: ([\s\S]+)$/,
    build: (m) => translate("errors.couldNotPreserveVault", { error: m[1] }),
  },
  {
    re: /^could not save the recovery code: ([\s\S]+)$/,
    build: (m) => translate("errors.couldNotSaveRecoveryCode", { error: m[1] }),
  },
  {
    re: /^could not write the export: ([\s\S]+)$/,
    build: (m) => translate("errors.couldNotWriteExport", { error: m[1] }),
  },
  {
    re: /^could not turn off biometric unlock: ([\s\S]+)$/,
    build: (m) => translate("errors.couldNotTurnOffBiometric", { error: m[1] }),
  },
  {
    re: /^could not turn on biometric unlock: ([\s\S]+)$/,
    build: (m) => translate("errors.couldNotTurnOnBiometric", { error: m[1] }),
  },
  {
    re: /^could not save the backup settings: ([\s\S]+)$/,
    build: (m) => translate("errors.couldNotSaveBackupSettings", { error: m[1] }),
  },
  {
    re: /^could not write the backup: ([\s\S]+)$/,
    build: (m) => translate("errors.couldNotWriteBackup", { error: m[1] }),
  },
  {
    re: /^could not open the browser: ([\s\S]+)$/,
    build: (m) => translate("errors.couldNotOpenBrowser", { error: m[1] }),
  },
  {
    re: /^could not save paired browsers: ([\s\S]+)$/,
    build: (m) => translate("errors.couldNotSavePairedBrowsers", { error: m[1] }),
  },
  {
    re: /^could not set up ([^:]+): ([\s\S]+)$/,
    build: (m) => translate("errors.couldNotSetUpBrowser", { name: m[1], error: m[2] }),
  },
  {
    re: /^browser connection unavailable: ([\s\S]+)$/,
    build: (m) => translate("errors.browserConnectionUnavailable", { error: m[1] }),
  },
  {
    re: /^could not read file: ([\s\S]+)$/,
    build: (m) => translate("errors.couldNotReadFile", { error: m[1] }),
  },
  {
    re: /^could not read ZIP archive: ([\s\S]+)$/,
    build: (m) => translate("errors.couldNotReadZip", { error: m[1] }),
  },
  {
    re: /^could not read ZIP entry: ([\s\S]+)$/,
    build: (m) => translate("errors.couldNotReadZipEntry", { error: m[1] }),
  },
  {
    re: /^could not read data\.json: ([\s\S]+)$/,
    build: (m) => translate("errors.couldNotReadDataJson", { error: m[1] }),
  },
  {
    re: /^could not read data\.pgp: ([\s\S]+)$/,
    build: (m) => translate("errors.couldNotReadDataPgp", { error: m[1] }),
  },
  {
    re: /^invalid Proton Pass JSON export: ([\s\S]+)$/,
    build: (m) => translate("errors.invalidProtonJson", { error: m[1] }),
  },
  {
    re: /^Could not install the update: ([\s\S]+)$/,
    build: (m) => translate("errors.updateInstallFailed", { error: m[1] }),
  },
  {
    re: /^Line (\d+): card details could not be read\.$/,
    build: (m) => translate("errors.importLineCard", { line: formatNumber(Number(m[1])) }),
  },
  {
    re: /^Line (\d+): 2FA could not be read \(([\s\S]+)\)\.$/,
    build: (m, inner) => translate("errors.importLine2fa", { line: formatNumber(Number(m[1])), error: inner(m[2]) }),
  },
  {
    re: /^Line (\d+): unsupported type “([\s\S]+)”, imported as note\.$/,
    build: (m) => translate("errors.importLineUnsupported", { line: formatNumber(Number(m[1])), type: m[2] }),
  },
  {
    re: /^Line (\d+): 2FA column could not be read\.$/,
    build: (m) => translate("errors.importLine2faColumn", { line: formatNumber(Number(m[1])) }),
  },
  {
    re: /^“([\s\S]+)”: 2FA could not be read \(([\s\S]+)\)\.$/,
    build: (m, inner) => translate("errors.importNamed2fa", { title: m[1], error: inner(m[2]) }),
  },
  {
    re: /^“([\s\S]+)”: type “([\s\S]+)” imported as note\.$/,
    build: (m) => translate("errors.importNamedUnsupported", { title: m[1], type: m[2] }),
  },
  {
    re: /^Line (\d+): ([\s\S]+)$/,
    build: (m, inner) => translate("errors.importLine", { line: formatNumber(Number(m[1])), error: inner(m[2]) }),
  },
];

/**
 * Translates known backend error messages into the active locale. Unknown
 * messages are returned unchanged so no information is lost.
 */
export function translateError(message: string): string {
  const trimmed = message.trim();
  if (!trimmed) return message;

  const exact = EXACT[trimmed];
  if (exact) return translate(exact);

  for (const { re, build } of PATTERNS) {
    const match = trimmed.match(re);
    if (match) return build(match, translateError);
  }

  const prefixes: Array<[string, string]> = [
    ["invalid input: ", "errors.invalidInputPrefix"],
    ["cryptographic error: ", "errors.cryptoPrefix"],
    ["serialization error: ", "errors.serializationPrefix"],
  ];
  for (const [prefix, key] of prefixes) {
    if (trimmed.startsWith(prefix)) {
      const detail = trimmed.slice(prefix.length);
      const translated = translateError(detail);
      if (translated !== detail) return translated;
      return translate(key, { detail });
    }
  }

  return message;
}
