// Touch ID sealing with a Secure Enclave key.
//
// CryptoKit is used (rather than a keychain item with access control) because
// its key reference can be stored in an ordinary file and works without a
// paid signing identity.
//
// Sealing is ECIES: an ephemeral key agrees with the enclave public key, so it
// needs no prompt. Opening needs the enclave private key, which needs Touch ID.
//
// Blob layout: u16 key length, key reference, 65-byte ephemeral public key,
// AES-GCM box.

import CryptoKit
import Foundation
import LocalAuthentication
import Security

private let ok: Int32 = 0
private let unavailable: Int32 = 1
private let cancelled: Int32 = 2
private let failed: Int32 = 3

private let info = Data("clauth-touch-id-v1".utf8)
private let publicKeyLength = 65

private func sealingKey(_ shared: SharedSecret) -> SymmetricKey {
    shared.hkdfDerivedSymmetricKey(
        using: SHA256.self, salt: Data(), sharedInfo: info, outputByteCount: 32)
}

private func emit(
    _ data: Data, _ out: UnsafeMutablePointer<UInt8>, _ capacity: Int,
    _ outLength: UnsafeMutablePointer<Int>
) -> Int32 {
    guard data.count <= capacity else { return failed }
    data.copyBytes(to: out, count: data.count)
    outLength.pointee = data.count
    return ok
}

@_cdecl("clauth_se_available")
public func clauthSeAvailable() -> Int32 {
    var error: NSError?
    let biometrics = LAContext().canEvaluatePolicy(
        .deviceOwnerAuthenticationWithBiometrics, error: &error)
    return SecureEnclave.isAvailable && biometrics ? 1 : 0
}

@_cdecl("clauth_se_seal")
public func clauthSeSeal(
    _ secret: UnsafePointer<UInt8>, _ secretLength: Int,
    _ out: UnsafeMutablePointer<UInt8>, _ capacity: Int,
    _ outLength: UnsafeMutablePointer<Int>
) -> Int32 {
    guard clauthSeAvailable() == 1 else { return unavailable }
    guard
        let access = SecAccessControlCreateWithFlags(
            nil, kSecAttrAccessibleWhenUnlockedThisDeviceOnly,
            [.privateKeyUsage, .biometryCurrentSet], nil)
    else { return failed }
    do {
        let key = try SecureEnclave.P256.KeyAgreement.PrivateKey(accessControl: access)
        let ephemeral = P256.KeyAgreement.PrivateKey()
        let shared = try ephemeral.sharedSecretFromKeyAgreement(with: key.publicKey)
        let box = try AES.GCM.seal(
            Data(bytes: secret, count: secretLength), using: sealingKey(shared))
        guard let combined = box.combined else { return failed }

        let reference = key.dataRepresentation
        var blob = Data([UInt8(reference.count >> 8), UInt8(reference.count & 0xff)])
        blob.append(reference)
        blob.append(ephemeral.publicKey.x963Representation)
        blob.append(combined)
        return emit(blob, out, capacity, outLength)
    } catch {
        return failed
    }
}

@_cdecl("clauth_se_unseal")
public func clauthSeUnseal(
    _ blob: UnsafePointer<UInt8>, _ blobLength: Int, _ reason: UnsafePointer<CChar>,
    _ out: UnsafeMutablePointer<UInt8>, _ capacity: Int,
    _ outLength: UnsafeMutablePointer<Int>
) -> Int32 {
    guard clauthSeAvailable() == 1 else { return unavailable }
    let data = Data(bytes: blob, count: blobLength)
    guard data.count > 2 else { return failed }
    let referenceLength = Int(data[0]) << 8 | Int(data[1])
    let publicStart = 2 + referenceLength
    let boxStart = publicStart + publicKeyLength
    guard data.count > boxStart else { return failed }

    let context = LAContext()
    context.localizedReason = String(cString: reason)
    // No "enter your macOS password" fallback: that is what the master
    // password is for.
    context.localizedFallbackTitle = ""
    do {
        let key = try SecureEnclave.P256.KeyAgreement.PrivateKey(
            dataRepresentation: data.subdata(in: 2..<publicStart),
            authenticationContext: context)
        let ephemeral = try P256.KeyAgreement.PublicKey(
            x963Representation: data.subdata(in: publicStart..<boxStart))
        let shared = try key.sharedSecretFromKeyAgreement(with: ephemeral)
        let box = try AES.GCM.SealedBox(combined: data.subdata(in: boxStart..<data.count))
        let secret = try AES.GCM.open(box, using: sealingKey(shared))
        return emit(secret, out, capacity, outLength)
    } catch let error as LAError where error.code == .userCancel || error.code == .appCancel {
        return cancelled
    } catch {
        return (error as NSError).code == Int(errSecUserCanceled) ? cancelled : failed
    }
}
