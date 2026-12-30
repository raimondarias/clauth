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

function readVarint(bytes: Uint8Array, pos: { value: number }): number {
  let value = 0;
  let shift = 0;
  while (pos.value < bytes.length) {
    const b = bytes[pos.value++];
    value |= (b & 0x7f) << shift;
    if ((b & 0x80) === 0) return value >>> 0;
    shift += 7;
  }
  throw new Error("Invalid varint in migration data");
}

interface MigrationAccount {
  secret: Uint8Array;
  name: string;
  issuer: string;
  algorithm: TotpConfig["algorithm"];
  digits: number;
}

function decodeOtpParameters(bytes: Uint8Array): MigrationAccount {
  let secret = new Uint8Array(0);
  let name = "";
  let issuer = "";
  let algorithm: TotpConfig["algorithm"] = "SHA1";
  let digits = 6;
  const pos = { value: 0 };
  const dec = new TextDecoder();
  while (pos.value < bytes.length) {
    const key = readVarint(bytes, pos);
    const field = key >> 3;
    const wire = key & 7;
    if (wire === 0) {
      const v = readVarint(bytes, pos);
      if (field === 4) algorithm = v === 2 ? "SHA256" : v === 3 ? "SHA512" : "SHA1";
      if (field === 5) digits = v === 2 ? 8 : 6;
    } else if (wire === 2) {
      const len = readVarint(bytes, pos);
      const chunk = bytes.subarray(pos.value, pos.value + len);
      pos.value += len;
      if (field === 1) secret = chunk;
      if (field === 2) name = dec.decode(chunk);
      if (field === 3) issuer = dec.decode(chunk);
    } else if (wire === 1) {
      pos.value += 8;
    } else if (wire === 5) {
      pos.value += 4;
    } else {
      throw new Error("Unsupported protobuf wire type");
    }
  }
  if (secret.length === 0) throw new Error("Migration account has no secret");
  return { secret, name, issuer, algorithm, digits };
}

function base32Encode(data: Uint8Array): string {
  const alphabet = "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
  let out = "";
  let buffer = 0;
  let bits = 0;
  for (const byte of data) {
    buffer = (buffer << 8) | byte;
    bits += 8;
    while (bits >= 5) {
      bits -= 5;
      out += alphabet[(buffer >> bits) & 0x1f];
    }
  }
  if (bits > 0) out += alphabet[(buffer << (5 - bits)) & 0x1f];
  return out;
}

export function parseGoogleMigration(input: string): TotpConfig[] {
  const trimmed = input.trim();
  let b64 = trimmed;
  const rest = trimmed.startsWith("otpauth-migration://") ? trimmed.slice("otpauth-migration://".length) : trimmed;
  const query = rest.includes("?") ? rest.slice(rest.indexOf("?") + 1) : rest;
  const dataParam = query.split("&").find((p) => p.startsWith("data="))?.slice(5);
  if (dataParam) b64 = dataParam;
  const decoded = decodeURIComponent(b64);
  const binary = atob(decoded.replace(/\s/g, ""));
  const bytes = Uint8Array.from(binary, (c) => c.charCodeAt(0));

  const accounts: MigrationAccount[] = [];
  const pos = { value: 0 };
  while (pos.value < bytes.length) {
    const key = readVarint(bytes, pos);
    const field = key >> 3;
    const wire = key & 7;
    if (wire === 2) {
      const len = readVarint(bytes, pos);
      const chunk = bytes.subarray(pos.value, pos.value + len);
      pos.value += len;
      if (field === 1) accounts.push(decodeOtpParameters(chunk));
    } else if (wire === 0) {
      readVarint(bytes, pos);
    } else if (wire === 1) {
      pos.value += 8;
    } else if (wire === 5) {
      pos.value += 4;
    } else {
      throw new Error("Unsupported protobuf wire type");
    }
  }
  return accounts.map((a) => ({
    secret: base32Encode(a.secret),
    issuer: a.issuer,
    account: a.name.startsWith(a.issuer) || !a.issuer ? a.name : `${a.issuer}:${a.name}`,
    digits: a.digits,
    period: 30,
    algorithm: a.algorithm,
  }));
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
