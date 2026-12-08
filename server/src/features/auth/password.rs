//! 口令哈希：只存哈希，不存明文（DESIGN“安全、身份与审批”）。
//!
//! 用 Argon2（慢哈希）：每个口令配一个随机“盐”，哈希结果自带参数，将来调参数不影响旧口令。

use crate::error::ApiError;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;

/// 口令最短长度（字符数）。太短的口令挡不住暴力破解。
pub const MIN_LEN: usize = 8;
/// 口令最长长度，防止超长输入拖慢哈希计算。
pub const MAX_LEN: usize = 256;

/// 把口令变成可入库的哈希字符串。
pub fn hash(passphrase: &str) -> Result<String, ApiError> {
    // 16 字节随机盐，来自系统安全随机源
    let mut raw = [0u8; 16];
    getrandom::fill(&mut raw).map_err(|_| ApiError::internal("无法获取系统随机数"))?;
    let salt = SaltString::encode_b64(&raw).map_err(|_| ApiError::internal("生成盐失败"))?;
    Argon2::default()
        .hash_password(passphrase.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|_| ApiError::internal("口令哈希失败"))
}

/// 校验口令是否匹配已存的哈希。哈希损坏时按“不匹配”处理。
pub fn verify(passphrase: &str, stored_hash: &str) -> bool {
    match PasswordHash::new(stored_hash) {
        Ok(parsed) => Argon2::default()
            .verify_password(passphrase.as_bytes(), &parsed)
            .is_ok(),
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 哈希不含明文且能校验() {
        let h = hash("correct horse battery").unwrap();
        assert!(!h.contains("correct horse"));
        assert!(verify("correct horse battery", &h));
        assert!(!verify("wrong passphrase", &h));
    }

    #[test]
    fn 同一口令每次哈希不同_因为盐不同() {
        assert_ne!(
            hash("same-passphrase").unwrap(),
            hash("same-passphrase").unwrap()
        );
    }

    #[test]
    fn 损坏的哈希按不匹配处理() {
        assert!(!verify("x", "not-a-hash"));
    }
}
