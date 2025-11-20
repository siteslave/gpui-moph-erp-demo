//! Configuration management with encryption support for sensitive data
//!
//! This module handles loading and saving application configuration to YAML files.
//! Sensitive fields (passwords, API keys, secrets) are encrypted using AES-256-GCM.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

use crate::crypto;

/// Database configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DbConfig {
    pub host: String,
    pub port: u16,
    pub database: String,
    pub user: String,
    /// Encrypted password (stored as base64 encrypted string)
    #[serde(rename = "password_encrypted")]
    pub password: String,
    pub ssl: bool,
}

impl Default for DbConfig {
    fn default() -> Self {
        Self {
            host: "localhost".to_string(),
            port: 3306,
            database: "hospital_db".to_string(),
            user: "root".to_string(),
            password: String::new(),
            ssl: false,
        }
    }
}

/// API configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiConfig {
    pub endpoint: String,
    /// Encrypted API key
    #[serde(rename = "api_key_encrypted")]
    pub api_key: String,
    /// Encrypted secret key
    #[serde(rename = "secret_key_encrypted")]
    pub secret_key: String,
    /// Hospcode (as string)
    pub hospcode: String,
    /// HIS provider identifier
    pub his_provider: String,
    /// Hospcode format/flag stored as a string (was previously a boolean).
    /// For compatibility with older files this defaults to an empty string when unset.
    pub hospcode_9_digits: String,
}

impl Default for ApiConfig {
    fn default() -> Self {
        Self {
            endpoint: "https://api.example.com".to_string(),
            api_key: String::new(),
            secret_key: String::new(),
            hospcode: String::new(),
            his_provider: "default".to_string(),
            // Default: empty string (unspecified)
            hospcode_9_digits: String::new(),
        }
    }
}

/// Application configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default)]
    pub database: DbConfig,
    #[serde(default)]
    pub api: ApiConfig,
    /// Version of config file format
    #[serde(default = "default_version")]
    pub version: u32,
}

fn default_version() -> u32 {
    1
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            database: DbConfig::default(),
            api: ApiConfig::default(),
            version: 1,
        }
    }
}

/// Encrypted version of DbConfig for serialization
#[derive(Serialize, Deserialize)]
struct DbConfigEncrypted {
    host: String,
    port: u16,
    database: String,
    user: String,
    password_encrypted: String,
    ssl: bool,
}

/// Encrypted version of ApiConfig for serialization
#[derive(Serialize, Deserialize)]
struct ApiConfigEncrypted {
    endpoint: String,
    api_key_encrypted: String,
    secret_key_encrypted: String,
    hospcode: String,
    his_provider: String,
    /// Hospcode format/flag stored as string. Default empty when missing in older files.
    #[serde(default)]
    hospcode_9_digits: String,
}

/// Encrypted version of AppConfig for serialization
#[derive(Serialize, Deserialize)]
struct AppConfigEncrypted {
    database: DbConfigEncrypted,
    api: ApiConfigEncrypted,
    version: u32,
}

impl AppConfig {
    /// Load configuration from YAML file
    ///
    /// Automatically decrypts sensitive fields using the master password
    pub fn load_from_file<P: AsRef<Path>>(path: P) -> Result<Self> {
        let path = path.as_ref();

        if !path.exists() {
            // Return default config if file doesn't exist
            return Ok(Self::default());
        }

        let contents = fs::read_to_string(path)
            .with_context(|| format!("Failed to read config file: {:?}", path))?;

        let encrypted: AppConfigEncrypted = serde_yaml::from_str(&contents)
            .with_context(|| format!("Failed to parse config file: {:?}", path))?;

        let master_password = crypto::get_master_password();

        // Decrypt sensitive fields
        let db_password = if encrypted.database.password_encrypted.is_empty() {
            String::new()
        } else {
            crypto::decrypt(&encrypted.database.password_encrypted, &master_password)
                .context("Failed to decrypt database password")?
        };

        let api_key = if encrypted.api.api_key_encrypted.is_empty() {
            String::new()
        } else {
            crypto::decrypt(&encrypted.api.api_key_encrypted, &master_password)
                .context("Failed to decrypt API key")?
        };

        let secret_key = if encrypted.api.secret_key_encrypted.is_empty() {
            String::new()
        } else {
            crypto::decrypt(&encrypted.api.secret_key_encrypted, &master_password)
                .context("Failed to decrypt secret key")?
        };

        Ok(AppConfig {
            database: DbConfig {
                host: encrypted.database.host,
                port: encrypted.database.port,
                database: encrypted.database.database,
                user: encrypted.database.user,
                password: db_password,
                ssl: encrypted.database.ssl,
            },
            api: ApiConfig {
                endpoint: encrypted.api.endpoint,
                api_key,
                secret_key,
                hospcode: encrypted.api.hospcode,
                his_provider: encrypted.api.his_provider,
                hospcode_9_digits: encrypted.api.hospcode_9_digits,
            },
            version: encrypted.version,
        })
    }

    /// Save configuration to YAML file
    ///
    /// Automatically encrypts sensitive fields before saving
    pub fn save_to_file<P: AsRef<Path>>(&self, path: P) -> Result<()> {
        let path = path.as_ref();
        let master_password = crypto::get_master_password();

        // Encrypt sensitive fields
        let db_password_encrypted = if self.database.password.is_empty() {
            String::new()
        } else {
            crypto::encrypt(&self.database.password, &master_password)
                .context("Failed to encrypt database password")?
        };

        let api_key_encrypted = if self.api.api_key.is_empty() {
            String::new()
        } else {
            crypto::encrypt(&self.api.api_key, &master_password)
                .context("Failed to encrypt API key")?
        };

        let secret_key_encrypted = if self.api.secret_key.is_empty() {
            String::new()
        } else {
            crypto::encrypt(&self.api.secret_key, &master_password)
                .context("Failed to encrypt secret key")?
        };

        let encrypted = AppConfigEncrypted {
            database: DbConfigEncrypted {
                host: self.database.host.clone(),
                port: self.database.port,
                database: self.database.database.clone(),
                user: self.database.user.clone(),
                password_encrypted: db_password_encrypted,
                ssl: self.database.ssl,
            },
            api: ApiConfigEncrypted {
                endpoint: self.api.endpoint.clone(),
                api_key_encrypted,
                secret_key_encrypted,
                hospcode: self.api.hospcode.clone(),
                his_provider: self.api.his_provider.clone(),
                hospcode_9_digits: self.api.hospcode_9_digits.clone(),
            },
            version: self.version,
        };

        // Create parent directory if it doesn't exist
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("Failed to create config directory: {:?}", parent))?;
        }

        let yaml =
            serde_yaml::to_string(&encrypted).context("Failed to serialize config to YAML")?;

        fs::write(path, yaml)
            .with_context(|| format!("Failed to write config file: {:?}", path))?;

        // Set file permissions to 600 (owner read/write only) on Unix systems
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let metadata = fs::metadata(path)?;
            let mut permissions = metadata.permissions();
            permissions.set_mode(0o600);
            fs::set_permissions(path, permissions)?;
        }

        Ok(())
    }

    /// Get default config file path
    pub fn default_path() -> std::path::PathBuf {
        std::env::current_dir()
            .unwrap_or_else(|_| std::path::PathBuf::from("."))
            .join("config.yaml")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    #[test]
    fn test_save_and_load_config() {
        // Set a test password
        unsafe {
            env::set_var(
                "NREFER_MASTER_PASSWORD",
                "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx",
            );
        }

        let temp_dir = env::temp_dir();
        let config_path = temp_dir.join("test_config.yaml");

        // Create test config
        let mut config = AppConfig::default();
        config.database.host = "test-db.example.com".to_string();
        config.database.password = "secret_db_password".to_string();
        config.api.api_key = "test_api_key_xyz".to_string();
        config.api.secret_key = "test_secret_key_abc".to_string();

        // Save config
        config.save_to_file(&config_path).unwrap();

        // Verify file exists
        assert!(config_path.exists());

        // Load config back
        let loaded = AppConfig::load_from_file(&config_path).unwrap();

        // Verify data matches
        assert_eq!(loaded.database.host, "test-db.example.com");
        assert_eq!(loaded.database.password, "secret_db_password");
        assert_eq!(loaded.api.api_key, "test_api_key_xyz");
        assert_eq!(loaded.api.secret_key, "test_secret_key_abc");

        // Verify passwords are encrypted in file
        let file_contents = fs::read_to_string(&config_path).unwrap();
        assert!(!file_contents.contains("secret_db_password"));
        assert!(!file_contents.contains("test_api_key_xyz"));
        assert!(!file_contents.contains("test_secret_key_abc"));
        assert!(file_contents.contains("password_encrypted:"));
        assert!(file_contents.contains("api_key_encrypted:"));
        assert!(file_contents.contains("secret_key_encrypted:"));

        // Clean up
        fs::remove_file(config_path).ok();
    }

    #[test]
    fn test_load_nonexistent_file() {
        let config = AppConfig::load_from_file("nonexistent_file.yaml").unwrap();
        assert_eq!(config.database.host, "localhost");
    }
}
