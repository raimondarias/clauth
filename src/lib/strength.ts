import { estimateEntropyBits } from "./generator";
import { translate } from "./i18n";

export interface StrengthResult {
  /** 0..4 */
  score: number;
  label: string;
  entropyBits: number;
  checks: { label: string; passed: boolean }[];
}

export function assessPassword(password: string): StrengthResult {
  const checks = [
    { label: translate("strength.checkLength12"), passed: password.length >= 12 },
    { label: translate("strength.checkLength16"), passed: password.length >= 16 },
    { label: translate("strength.checkCase"), passed: /[a-z]/.test(password) && /[A-Z]/.test(password) },
    { label: translate("strength.checkNumber"), passed: /[0-9]/.test(password) },
    { label: translate("strength.checkSymbol"), passed: /[^A-Za-z0-9]/.test(password) },
    {
      label: translate("strength.checkPattern"),
      passed: password.length > 0 && !/(123|abc|qwerty|password|letmein)/i.test(password),
    },
  ];
  const entropyBits = estimateEntropyBits(password);
  let score = 0;
  if (entropyBits >= 28) score = 1;
  if (entropyBits >= 50) score = 2;
  if (entropyBits >= 75) score = 3;
  if (entropyBits >= 100) score = 4;
  if (password.length > 0 && entropyBits < 28) score = 0;
  const labels = [
    translate("strength.veryWeak"),
    translate("strength.weak"),
    translate("strength.fair"),
    translate("strength.strong"),
    translate("strength.excellent"),
  ];
  return { score, label: labels[score], entropyBits: Math.round(entropyBits), checks };
}

export const MIN_MASTER_PASSWORD_LENGTH = 12;
