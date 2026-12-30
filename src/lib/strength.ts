import { estimateEntropyBits } from "./generator";

export interface StrengthResult {
  /** 0..4 */
  score: number;
  label: string;
  entropyBits: number;
  checks: { label: string; passed: boolean }[];
}

export function assessPassword(password: string): StrengthResult {
  const checks = [
    { label: "At least 12 characters", passed: password.length >= 12 },
    { label: "At least 16 characters", passed: password.length >= 16 },
    { label: "Mixes upper and lower case", passed: /[a-z]/.test(password) && /[A-Z]/.test(password) },
    { label: "Contains a number", passed: /[0-9]/.test(password) },
    { label: "Contains a symbol", passed: /[^A-Za-z0-9]/.test(password) },
    {
      label: "No common pattern (123, abc, qwerty…)",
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
  const labels = ["Very weak", "Weak", "Fair", "Strong", "Excellent"];
  return { score, label: labels[score], entropyBits: Math.round(entropyBits), checks };
}

export const MIN_MASTER_PASSWORD_LENGTH = 12;
