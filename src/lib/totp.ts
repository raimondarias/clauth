import type { TotpConfig, TotpNow } from "./types";

// Browser/demo-mode TOTP (RFC 4226/6238). In the Tauri app the Rust core
// computes codes (see crates/clauth-core/src/totp.rs, verified against the
// RFC test vectors) and this file is only used for `npm run dev` previews.
const BASE32_ALPHABET = "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

export function base32Decode(input: string): Uint8Array {
  const cleaned = input.replace(/[\s-]/g, "").toUpperCase().replace(/=+$/, "");
  const bytes: number[] = [];
  let buffer = 0;
  let bitsLeft = 0;
  for (const ch of cleaned) {
    const value = BASE32_ALPHABET.indexOf(ch);
    if (value < 0) throw new Error("Invalid base32 character in TOTP secret");
    buffer = (buffer << 5) | value;
    bitsLeft += 5;
    if (bitsLeft >= 8) {
      bitsLeft -= 8;
      bytes.push((buffer >> bitsLeft) & 0xff);
    }
  }
  return new Uint8Array(bytes);
}

async function hmacDigest(algorithm: string, key: Uint8Array, msg: Uint8Array): Promise<Uint8Array> {
  const cryptoKey = await window.crypto.subtle.importKey("raw", key, { name: "HMAC", hash: algorithm }, false, [
    "sign",
  ]);
  const sig = await window.crypto.subtle.sign("HMAC", cryptoKey, msg);
  return new Uint8Array(sig);
}

export async function hotp(secretBytes: Uint8Array, counter: number, digits: number, algorithm: string): Promise<string> {
  const msg = new Uint8Array(8);
  new DataView(msg.buffer).setBigUint64(0, BigInt(counter));
  const hashName = algorithm === "SHA256" ? "SHA-256" : algorithm === "SHA512" ? "SHA-512" : "SHA-1";
  const hash = await hmacDigest(hashName, secretBytes, msg);
  const offset = hash[hash.length - 1] & 0x0f;
  const binary =
    (((hash[offset] & 0x7f) << 24) | (hash[offset + 1] << 16) | (hash[offset + 2] << 8) | hash[offset + 3]) >>> 0;
  return String(binary % 10 ** digits).padStart(digits, "0");
}

export async function totpNow(cfg: TotpConfig, unixSeconds = Math.floor(Date.now() / 1000)): Promise<TotpNow> {
  const secret = base32Decode(cfg.secret);
  const counter = Math.floor(unixSeconds / cfg.period);
  const code = await hotp(secret, counter, cfg.digits, cfg.algorithm);
  const elapsed = unixSeconds % cfg.period;
  return { code, remainingSecs: cfg.period - elapsed, period: cfg.period, digits: cfg.digits };
}

export function parseOtpauthUri(uri: string): TotpConfig {
  const trimmed = uri.trim();
  if (!trimmed.startsWith("otpauth://")) throw new Error("Not an otpauth:// URI");
  const rest = trimmed.slice("otpauth://".length);
  const slash = rest.indexOf("/");
  if (slash < 0) throw new Error("Malformed otpauth URI");
  const kind = rest.slice(0, slash);
  if (kind !== "totp" && kind !== "hotp") throw new Error("Only totp/hotp URIs are supported");
  const afterKind = rest.slice(slash + 1);
  const qIndex = afterKind.indexOf("?");
  const label = decodeURIComponent(qIndex >= 0 ? afterKind.slice(0, qIndex) : afterKind);
  const query = qIndex >= 0 ? afterKind.slice(qIndex + 1) : "";
  const params = new URLSearchParams(query);
  const secret = (params.get("secret") ?? "").replace(/[\s-]/g, "").toUpperCase();
  if (!secret) throw new Error("otpauth URI has no secret");
  base32Decode(secret);
  const [labelIssuer = "", labelAccount = ""] = label.includes(":") ? label.split(":", 2) : ["", label];
  return {
    secret,
    issuer: params.get("issuer") ?? labelIssuer.trim(),
    account: params.get("account") ?? labelAccount.trim(),
    digits: Number(params.get("digits") ?? 6),
    period: Number(params.get("period") ?? 30),
    algorithm: ((params.get("algorithm") ?? "SHA1").toUpperCase() as TotpConfig["algorithm"]) || "SHA1",
  };
}
