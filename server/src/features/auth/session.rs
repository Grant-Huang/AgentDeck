//! 会话令牌：浏览器 cookie 里放随机令牌，数据库里只放令牌的 SHA-256。
//! 这样即使数据库文件泄露，也拿不到能直接用的登录凭证。

use crate::error::ApiError;
use sha2::{Digest, Sha256};

/// cookie 的名字。
pub const COOKIE_NAME: &str = "agentdeck_session";
/// 会话有效期：8 小时（秒）。
pub const TTL_SECS: i64 = 8 * 60 * 60;

/// 当前时间（Unix 秒）。
pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// 字节转十六进制字符串。
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// 生成新令牌：32 字节安全随机数，64 个十六进制字符。
pub fn new_token() -> Result<String, ApiError> {
    let mut raw = [0u8; 32];
    getrandom::fill(&mut raw).map_err(|_| ApiError::internal("无法获取系统随机数"))?;
    Ok(hex(&raw))
}

/// 令牌的入库形式（SHA-256 十六进制）。
pub fn hash_token(token: &str) -> String {
    hex(&Sha256::digest(token.as_bytes()))
}

/// 登录成功后下发的 Set-Cookie 值：HttpOnly（脚本读不到）+ SameSite=Strict（不随跨站请求发送）。
pub fn set_cookie_value(token: &str) -> String {
    format!("{COOKIE_NAME}={token}; HttpOnly; SameSite=Strict; Path=/; Max-Age={TTL_SECS}")
}

/// 退出登录时让浏览器删除 cookie。
pub fn clear_cookie_value() -> String {
    format!("{COOKIE_NAME}=; HttpOnly; SameSite=Strict; Path=/; Max-Age=0")
}

/// 从 Cookie 请求头里取出令牌。
pub fn token_from_cookie_header(header: &str) -> Option<String> {
    header.split(';').find_map(|part| {
        let (k, v) = part.trim().split_once('=')?;
        (k == COOKIE_NAME && !v.is_empty()).then(|| v.to_string())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 令牌随机且哈希固定() {
        let a = new_token().unwrap();
        assert_eq!(a.len(), 64);
        assert_ne!(a, new_token().unwrap());
        assert_eq!(hash_token(&a), hash_token(&a));
        assert_ne!(hash_token(&a), a);
    }

    #[test]
    fn cookie_带安全属性() {
        let c = set_cookie_value("abc");
        assert!(c.contains("HttpOnly") && c.contains("SameSite=Strict"));
    }

    #[test]
    fn 从多个_cookie_里取出会话令牌() {
        let h = format!("a=1; {COOKIE_NAME}=tok; b=2");
        assert_eq!(token_from_cookie_header(&h).as_deref(), Some("tok"));
        assert_eq!(token_from_cookie_header("a=1"), None);
    }
}
