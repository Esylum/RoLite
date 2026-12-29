use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Key, Nonce};
use rand::RngCore;
use std::path::Path;
use zeroize::Zeroizing;

pub struct Vault {
    dek: Zeroizing<[u8; 32]>,
}

impl Vault {
    /// Loads existing DPAPI-wrapped DEK from `<data_dir>/vault.key`, or creates a new one.
    pub fn open_or_create(data_dir: &Path) -> Result<Self, String> {
        std::fs::create_dir_all(data_dir).map_err(|e| format!("create data dir: {e}"))?;
        let key_path = data_dir.join("vault.key");

        if key_path.exists() {
            let wrapped = std::fs::read(&key_path).map_err(|e| format!("read vault.key: {e}"))?;
            let raw = dpapi_unprotect(&wrapped)?;
            if raw.len() != 32 {
                return Err("vault.key unwrapped to invalid key length".to_string());
            }
            let mut arr = [0u8; 32];
            arr.copy_from_slice(&raw);
            Ok(Self {
                dek: Zeroizing::new(arr),
            })
        } else {
            let mut arr = [0u8; 32];
            rand::thread_rng().fill_bytes(&mut arr);
            let wrapped = dpapi_protect(&arr)?;
            std::fs::write(&key_path, &wrapped).map_err(|e| format!("write vault.key: {e}"))?;
            Ok(Self {
                dek: Zeroizing::new(arr),
            })
        }
    }

    /// Encrypts a `.ROBLOSECURITY` cookie with AES-256-GCM and row-bound AAD.
    pub fn encrypt_cookie(&self, aad: &str, plaintext: &str) -> Result<(Vec<u8>, Vec<u8>), String> {
        let key = Key::<Aes256Gcm>::from_slice(&*self.dek);
        let cipher = Aes256Gcm::new(key);
        let mut nonce_bytes = [0u8; 12];
        rand::thread_rng().fill_bytes(&mut nonce_bytes);
        let nonce = Nonce::from_slice(&nonce_bytes);

        let ciphertext = cipher
            .encrypt(
                nonce,
                Payload {
                    msg: plaintext.as_bytes(),
                    aad: aad.as_bytes(),
                },
            )
            .map_err(|e| format!("AES-GCM encrypt failed: {e}"))?;

        Ok((ciphertext, nonce_bytes.to_vec()))
    }

    /// Decrypts a stored `.ROBLOSECURITY` cookie into a zeroizing string.
    pub fn decrypt_cookie(
        &self,
        aad: &str,
        ciphertext: &[u8],
        nonce_bytes: &[u8],
    ) -> Result<Zeroizing<String>, String> {
        if nonce_bytes.len() != 12 {
            return Err("invalid nonce length".to_string());
        }
        let key = Key::<Aes256Gcm>::from_slice(&*self.dek);
        let cipher = Aes256Gcm::new(key);
        let nonce = Nonce::from_slice(nonce_bytes);

        let plain = cipher
            .decrypt(
                nonce,
                Payload {
                    msg: ciphertext,
                    aad: aad.as_bytes(),
                },
            )
            .map_err(|_| "AES-GCM decrypt failed (wrong key or tampered AAD)".to_string())?;

        let s = String::from_utf8(plain).map_err(|e| format!("invalid utf8 cookie: {e}"))?;
        Ok(Zeroizing::new(s))
    }
}

#[cfg(windows)]
fn dpapi_protect(data: &[u8]) -> Result<Vec<u8>, String> {
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Cryptography::{
        CryptProtectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    let input = CRYPT_INTEGER_BLOB {
        cbData: data.len() as u32,
        pbData: data.as_ptr() as *mut u8,
    };
    let mut output = CRYPT_INTEGER_BLOB::default();

    unsafe {
        CryptProtectData(
            &input,
            None,
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
        .map_err(|e| format!("DPAPI CryptProtectData failed: {e}"))?;

        let slice = std::slice::from_raw_parts(output.pbData, output.cbData as usize);
        let result = slice.to_vec();
        let _ = LocalFree(HLOCAL(output.pbData as *mut core::ffi::c_void));
        Ok(result)
    }
}

#[cfg(windows)]
fn dpapi_unprotect(data: &[u8]) -> Result<Zeroizing<Vec<u8>>, String> {
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Cryptography::{
        CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    let input = CRYPT_INTEGER_BLOB {
        cbData: data.len() as u32,
        pbData: data.as_ptr() as *mut u8,
    };
    let mut output = CRYPT_INTEGER_BLOB::default();

    unsafe {
        CryptUnprotectData(
            &input,
            None,
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
        .map_err(|e| format!("DPAPI CryptUnprotectData failed: {e}"))?;

        let slice = std::slice::from_raw_parts(output.pbData, output.cbData as usize);
        let result = Zeroizing::new(slice.to_vec());
        let _ = LocalFree(HLOCAL(output.pbData as *mut core::ffi::c_void));
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dpapi_and_aes_gcm_roundtrip_and_aad_check() {
        let dir = std::env::temp_dir().join(format!("rolite_vault_test_{}", uuid::Uuid::new_v4()));
        let vault1 = Vault::open_or_create(&dir).expect("create vault");
        let (ct, nonce) = vault1
            .encrypt_cookie("user:12345", "_|WARNING:-DO-NOT-SHARE-THIS|--TEST_COOKIE")
            .expect("encrypt");

        // Re-open vault from disk to verify DPAPI persistence
        let vault2 = Vault::open_or_create(&dir).expect("reopen vault");
        let dec = vault2
            .decrypt_cookie("user:12345", &ct, &nonce)
            .expect("decrypt");
        assert_eq!(&*dec, "_|WARNING:-DO-NOT-SHARE-THIS|--TEST_COOKIE");

        // Tampered AAD must fail
        assert!(vault2.decrypt_cookie("user:99999", &ct, &nonce).is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
