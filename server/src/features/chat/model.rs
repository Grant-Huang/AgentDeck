//! 云端模型客户端（工单 15）。走 OpenAI 兼容的 `/chat/completions` 接口（decisions/007：LLM 用云端服务）。
//!
//! 铁律（工单 15 验收项）：
//! - 密钥只出现在发往模型接口的 `Authorization` 头里；不进日志、不进数据库、不进任何响应体；
//! - 错误说明只带 HTTP 状态码或连接失败这类笼统原因，不回显上游响应内容（里面可能有敏感信息）；
//! - 发送给模型的只有会话里的对话文字（role + content），不夹带业务数据，也不注入系统提示。

use crate::error::{ApiError, ErrorCode};
use futures_util::StreamExt;
use serde_json::{json, Value};

/// 环境变量名（README 说明）：接口地址、密钥、模型名，三者都须提供。
pub const ENV_BASE_URL: &str = "AGENTDECK_MODEL_BASE_URL";
pub const ENV_API_KEY: &str = "AGENTDECK_MODEL_API_KEY";
pub const ENV_MODEL: &str = "AGENTDECK_MODEL_NAME";

/// 模型接口配置。`Debug` 已脱敏：密钥只显示长度。
#[derive(Clone)]
pub struct ModelConfig {
    /// 接口根地址，例如 `https://api.example.com/v1`
    pub base_url: String,
    /// 密钥（私有，只在请求头里使用；没有 getter，外界拿不到）
    api_key: String,
    /// 模型名
    pub model: String,
    /// HTTP 客户端（复用连接池）
    client: reqwest::Client,
}

impl std::fmt::Debug for ModelConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ModelConfig")
            .field("base_url", &self.base_url)
            .field("api_key", &format!("<已隐藏，{} 字符>", self.api_key.len()))
            .field("model", &self.model)
            .finish()
    }
}

impl ModelConfig {
    /// 测试与装配用：直接给三个值。
    pub fn new(base_url: &str, api_key: &str, model: &str) -> ModelConfig {
        let client = reqwest::Client::builder()
            .connect_timeout(std::time::Duration::from_secs(10))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        ModelConfig {
            base_url: base_url.trim_end_matches('/').to_string(),
            api_key: api_key.to_string(),
            model: model.to_string(),
            client,
        }
    }

    /// 从环境变量读配置；三者缺一返回 `None`（接口层据此报 E_MODEL_NOT_CONFIGURED）。
    pub fn from_env() -> Option<ModelConfig> {
        let read = |k: &str| {
            std::env::var(k)
                .ok()
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
        };
        Some(ModelConfig::new(
            &read(ENV_BASE_URL)?,
            &read(ENV_API_KEY)?,
            &read(ENV_MODEL)?,
        ))
    }

    /// 请求体：只有对话历史（role + content）。密钥不在这里。
    fn chat_body(&self, history: &[crate::features::chat::store::ChatMessage], stream: bool) -> Value {
        let messages: Vec<Value> = history
            .iter()
            .map(|m| json!({"role": m.role, "content": m.content}))
            .collect();
        json!({"model": self.model, "messages": messages, "stream": stream})
    }

    fn request(&self, history: &[crate::features::chat::store::ChatMessage]) -> reqwest::RequestBuilder {
        self.client
            .post(format!("{}/chat/completions", self.base_url))
            .bearer_auth(&self.api_key)
            .json(&self.chat_body(history, false))
    }

    /// 非流式：返回助手回答全文。
    pub async fn complete(
        &self,
        history: &[crate::features::chat::store::ChatMessage],
    ) -> Result<String, ApiError> {
        let resp = self
            .request(history)
            .timeout(std::time::Duration::from_secs(120))
            .send()
            .await
            .map_err(upstream_error)?;
        let status = resp.status();
        if !status.is_success() {
            // 只报状态码；上游的错误正文不回显（可能含敏感信息）
            return Err(ApiError::new(
                ErrorCode::ModelUpstream,
                format!("模型接口返回状态码 {status}"),
            ));
        }
        let body: Value = resp.json().await.map_err(|_| {
            ApiError::new(ErrorCode::ModelUpstream, "模型接口返回的不是合法 JSON")
        })?;
        let content = body["choices"][0]["message"]["content"]
            .as_str()
            .ok_or_else(|| {
                ApiError::new(ErrorCode::ModelUpstream, "模型接口响应里没有回答内容")
            })?;
        Ok(content.to_string())
    }

    /// 流式：每收到一段回答文本就调一次 `on_delta`；结束后返回全文。
    /// 中途失败返回 `Err`，已收到的部分不作为最终回答入库。
    pub async fn complete_stream(
        &self,
        history: &[crate::features::chat::store::ChatMessage],
        mut on_delta: impl FnMut(&str),
    ) -> Result<(), ApiError> {
        let resp = self
            .client
            .post(format!("{}/chat/completions", self.base_url))
            .bearer_auth(&self.api_key)
            .json(&self.chat_body(history, true))
            .send()
            .await
            .map_err(upstream_error)?;
        let status = resp.status();
        if !status.is_success() {
            return Err(ApiError::new(
                ErrorCode::ModelUpstream,
                format!("模型接口返回状态码 {status}"),
            ));
        }
        let mut stream = resp.bytes_stream();
        let mut line_buf = String::new();
        let mut any = false;
        while let Some(chunk) = stream.next().await {
            let bytes = chunk.map_err(upstream_error)?;
            line_buf.push_str(&String::from_utf8_lossy(&bytes));
            // SSE 按“空行”分帧；data: 行可能一条 chunk 里有多条
            while let Some(pos) = line_buf.find("\n\n") {
                let frame: String = line_buf.drain(..pos + 2).collect();
                for line in frame.lines() {
                    let Some(data) = line.strip_prefix("data:") else {
                        continue;
                    };
                    let data = data.trim();
                    if data == "[DONE]" {
                        return Ok(());
                    }
                    let Ok(v) = serde_json::from_str::<Value>(data) else {
                        continue; // 注释行等非 JSON 数据，忽略
                    };
                    if let Some(piece) = v["choices"][0]["delta"]["content"].as_str() {
                        if !piece.is_empty() {
                            any = true;
                            on_delta(piece);
                        }
                    }
                }
            }
        }
        if any || line_buf.trim().is_empty() {
            Ok(())
        } else {
            // 流结束但没有 [DONE]，也没解析出内容：按上游异常处理
            Err(ApiError::new(ErrorCode::ModelUpstream, "模型流式响应异常结束"))
        }
    }
}

/// 上游失败一律转成 E_MODEL_UPSTREAM；说明只带笼统原因，不带 URL 与上游响应。
fn upstream_error(e: reqwest::Error) -> ApiError {
    let reason = if e.is_timeout() {
        "连接模型接口超时"
    } else if e.is_connect() {
        "无法连接模型接口"
    } else {
        "模型接口通信失败"
    };
    ApiError::new(ErrorCode::ModelUpstream, reason)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::chat::store::ChatMessage;

    fn msg(role: &str, content: &str) -> ChatMessage {
        ChatMessage {
            id: 0,
            role: role.to_string(),
            content: content.to_string(),
            created_at: 0,
        }
    }

    #[test]
    fn debug_输出不含密钥() {
        let cfg = ModelConfig::new("http://127.0.0.1:9", "SECRET-KEY-ABC123", "test-model");
        let text = format!("{cfg:?}");
        assert!(!text.contains("SECRET-KEY-ABC123"), "Debug 输出泄漏了密钥：{text}");
        assert!(text.contains("已隐藏"));
    }

    #[test]
    fn 请求体只有对话内容不含密钥() {
        let cfg = ModelConfig::new("http://127.0.0.1:9", "SECRET-KEY-ABC123", "test-model");
        let body = cfg.chat_body(&[msg("user", "今天有什么安排")], true);
        let text = body.to_string();
        assert!(!text.contains("SECRET-KEY-ABC123"), "请求体里不该有密钥");
        assert_eq!(body["model"], "test-model");
        assert_eq!(body["messages"][0]["role"], "user");
        assert_eq!(body["messages"][0]["content"], "今天有什么安排");
    }

    #[test]
    fn from_env_缺一不可() {
        // 注意：并发测试共享进程环境，本测试只验证“缺一个就失败”；
        // 常规路径（三个都设置）的行为由 chat_flow.rs 的接口测试覆盖。
        std::env::remove_var(ENV_BASE_URL);
        std::env::remove_var(ENV_API_KEY);
        std::env::remove_var(ENV_MODEL);
        assert!(ModelConfig::from_env().is_none());
    }

    #[tokio::test]
    async fn 非流式_上游500时错误说明不含密钥与响应内容() {
        // 起一个总是 500 的上游
        let app = axum::Router::new()
            .route(
                "/v1/chat/completions",
                axum::routing::post(|| async { (axum::http::StatusCode::INTERNAL_SERVER_ERROR, "SECRET-KEY-ABC123 泄漏尝试") }),
            );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let cfg = ModelConfig::new(
            &format!("http://{addr}/v1"),
            "SECRET-KEY-ABC123",
            "test-model",
        );
        let err = cfg.complete(&[msg("user", "你好")]).await.unwrap_err();
        assert_eq!(err.code, ErrorCode::ModelUpstream);
        let text = format!("{} {}", err.message, err.code.as_str());
        assert!(!text.contains("SECRET-KEY-ABC123"), "错误说明泄漏了密钥");
        assert!(!text.contains("泄漏尝试"), "错误说明回显了上游内容");
    }
}
