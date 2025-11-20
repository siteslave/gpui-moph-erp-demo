//! Cryptographic utilities for encrypting and decrypting sensitive configuration data
//!
//! Uses AES-256-GCM for encryption and PBKDF2 for key derivation from a master password.

use aes_gcm::{
    Aes256Gcm, Nonce,
    aead::{Aead, KeyInit, OsRng},
};
use anyhow::{Context, Result};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use pbkdf2::pbkdf2_hmac;
use rand::RngCore;
use sha2::Sha256;

/// Number of PBKDF2 iterations (higher = more secure but slower)
const PBKDF2_ITERATIONS: u32 = 50_000;

/// Salt length in bytes
const SALT_LENGTH: usize = 16;

/// Nonce length for AES-GCM (12 bytes is standard)
const NONCE_LENGTH: usize = 12;

/// Derived key length (32 bytes for AES-256)
const KEY_LENGTH: usize = 32;

/// Encrypted data structure containing salt, nonce, and ciphertext
#[derive(Debug)]
pub struct EncryptedData {
    pub salt: Vec<u8>,
    pub nonce: Vec<u8>,
    pub ciphertext: Vec<u8>,
}

impl EncryptedData {
    /// Encode to base64 string in format: salt.nonce.ciphertext
    pub fn to_base64(&self) -> String {
        format!(
            "{}.{}.{}",
            BASE64.encode(&self.salt),
            BASE64.encode(&self.nonce),
            BASE64.encode(&self.ciphertext)
        )
    }

    /// Decode from base64 string
    pub fn from_base64(encoded: &str) -> Result<Self> {
        let parts: Vec<&str> = encoded.split('.').collect();
        if parts.len() != 3 {
            anyhow::bail!("Invalid encrypted data format");
        }

        Ok(EncryptedData {
            salt: BASE64.decode(parts[0]).context("Failed to decode salt")?,
            nonce: BASE64.decode(parts[1]).context("Failed to decode nonce")?,
            ciphertext: BASE64
                .decode(parts[2])
                .context("Failed to decode ciphertext")?,
        })
    }
}

/// Derive encryption key from password using PBKDF2
fn derive_key(password: &str, salt: &[u8]) -> [u8; KEY_LENGTH] {
    let mut key = [0u8; KEY_LENGTH];
    pbkdf2_hmac::<Sha256>(password.as_bytes(), salt, PBKDF2_ITERATIONS, &mut key);
    key
}

/// Encrypt plaintext using AES-256-GCM
///
/// # Arguments
/// * `plaintext` - The data to encrypt
/// * `password` - Master password for encryption
///
/// # Returns
/// Base64-encoded string containing salt, nonce, and ciphertext
pub fn encrypt(plaintext: &str, password: &str) -> Result<String> {
    // Generate random salt
    let mut salt = vec![0u8; SALT_LENGTH];
    OsRng.fill_bytes(&mut salt);

    // Derive key from password
    let key = derive_key(password, &salt);

    // Create cipher
    let cipher = Aes256Gcm::new_from_slice(&key).context("Failed to create cipher")?;

    // Generate random nonce
    let mut nonce_bytes = [0u8; NONCE_LENGTH];
    OsRng.fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);

    // Encrypt
    let ciphertext = cipher
        .encrypt(nonce, plaintext.as_bytes())
        .map_err(|e| anyhow::anyhow!("Encryption failed: {}", e))?;

    // Encode to base64
    let encrypted = EncryptedData {
        salt,
        nonce: nonce_bytes.to_vec(),
        ciphertext,
    };

    Ok(encrypted.to_base64())
}

/// Decrypt ciphertext using AES-256-GCM
///
/// # Arguments
/// * `encrypted_str` - Base64-encoded encrypted data
/// * `password` - Master password for decryption
///
/// # Returns
/// Decrypted plaintext
pub fn decrypt(encrypted_str: &str, password: &str) -> Result<String> {
    // Decode from base64
    let encrypted = EncryptedData::from_base64(encrypted_str)?;

    // Derive key from password
    let key = derive_key(password, &encrypted.salt);

    // Create cipher
    let cipher = Aes256Gcm::new_from_slice(&key).context("Failed to create cipher")?;

    // Create nonce
    let nonce = Nonce::from_slice(&encrypted.nonce);

    // Decrypt
    let plaintext = cipher
        .decrypt(nonce, encrypted.ciphertext.as_ref())
        .map_err(|e| anyhow::anyhow!("Decryption failed (wrong password?): {}", e))?;

    String::from_utf8(plaintext).context("Invalid UTF-8 in decrypted data")
}

/// Get or create master password from environment variable
/// Falls back to a default password if not set (NOT RECOMMENDED FOR PRODUCTION)
pub fn get_master_password() -> String {
    std::env::var("NREFER_MASTER_PASSWORD").unwrap_or_else(|_| {
        // Default password - should be changed in production!
        "anJuR3NDWEJ1Z2ZzRU1NZnhCRnhZc2k0SlJtdHBX".to_string()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_encrypt_decrypt() {
        let plaintext = "sensitive_database_password_123";
        let password = "test_master_password";

        let encrypted = encrypt(plaintext, password).unwrap();
        let decrypted = decrypt(&encrypted, password).unwrap();

        assert_eq!(plaintext, decrypted);
    }

    #[test]
    fn test_wrong_password() {
        let plaintext = "secret_data";
        let password = "correct_password";
        let wrong_password = "wrong_password";

        let encrypted = encrypt(plaintext, password).unwrap();
        let result = decrypt(&encrypted, wrong_password);

        assert!(result.is_err());
    }

    #[test]
    fn test_different_encryptions_are_different() {
        let plaintext = "same_text";
        let password = "same_password";

        let encrypted1 = encrypt(plaintext, password).unwrap();
        let encrypted2 = encrypt(plaintext, password).unwrap();

        // Should be different due to random salt and nonce
        assert_ne!(encrypted1, encrypted2);

        // But both should decrypt correctly
        assert_eq!(decrypt(&encrypted1, password).unwrap(), plaintext);
        assert_eq!(decrypt(&encrypted2, password).unwrap(), plaintext);
    }
}
