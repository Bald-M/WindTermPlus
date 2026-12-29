//! HTTP transport for OpenAI-compatible services and Anthropic Messages.
use super::{
    credentials::Secret,
    provider::{Endpoint, Provider, Reply, Service, is_loopback},
};
use crate::language::UiError;
use reqwest::{Client, RequestBuilder, StatusCode, header, redirect::Policy};
use serde_json::{Value, json};

const MAX_REPLY: usize = 1024 * 1024;

pub(super) struct HttpProvider {
    client: Client,
    endpoint: Endpoint,
    key: Option<Secret>,
}

impl HttpProvider {
    pub fn new(endpoint: Endpoint, key: Option<Secret>) -> Result<Self, UiError> {
        // A redirect could carry the prompt to an address the user never configured.
        let mut client = Client::builder()
            .redirect(Policy::none())
            .timeout(endpoint.timeout);
        if is_loopback(&endpoint.base) {
            client = client.no_proxy();
        }
        let client = client.build().map_err(|e| {
            UiError::new("Cannot start a secure connection", "无法建立安全连接")
                .with_detail(e.without_url())
        })?;
        Ok(Self {
            client,
            endpoint,
            key,
        })
    }

    fn send(&self, request: RequestBuilder) -> Reply<Value> {
        let key = self.key.clone();
        let mut request = request.header(header::ACCEPT, "application/json");
        if self.endpoint.service == Service::Anthropic {
            request = request.header("anthropic-version", "2023-06-01");
            if let Some(key) = &key {
                let Ok(mut value) = header::HeaderValue::from_str(key.expose()) else {
                    return Box::pin(async {
                        Err(UiError::new("Invalid API key", "API Key 格式无效"))
                    });
                };
                value.set_sensitive(true);
                request = request.header("x-api-key", value);
            }
        } else if let Some(key) = &key {
            request = request.bearer_auth(key.expose());
        }
        Box::pin(async move {
            let mut response = request.send().await.map_err(transport)?;
            let status = response.status();
            let mut body = Vec::new();
            while let Some(chunk) = response.chunk().await.map_err(transport)? {
                if body.len() + chunk.len() > MAX_REPLY {
                    return Err(UiError::new(
                        "The service returned too much data",
                        "服务返回的数据过大",
                    ));
                }
                body.extend_from_slice(&chunk);
            }
            if !status.is_success() {
                return Err(rejected(status, &body, key.as_ref()));
            }
            serde_json::from_slice(&body).map_err(|_| unreadable())
        })
    }
}

fn unreadable() -> UiError {
    UiError::new(
        "The service did not return a valid reply. Check the API address",
        "服务未返回有效内容，请检查接口地址",
    )
}

fn transport(e: reqwest::Error) -> UiError {
    if e.is_timeout() {
        UiError::new("The request timed out", "请求超时")
    } else if e.is_connect() {
        UiError::new(
            "Cannot connect to the AI service",
            "无法连接 AI 服务，请检查网络和接口地址",
        )
    } else {
        UiError::new("The connection was interrupted", "连接中断").with_detail(e.without_url())
    }
}

// Services sometimes quote the rejected credential. Never repeat it.
fn rejected(status: StatusCode, body: &[u8], key: Option<&Secret>) -> UiError {
    let error = match status.as_u16() {
        401 | 403 => UiError::new("The API key was rejected", "API Key 无效或无权限"),
        404 => UiError::new(
            "API address or model not found",
            "找不到接口或模型，请检查地址和模型名称",
        ),
        429 => UiError::new(
            "Too many requests or no quota left",
            "请求过于频繁或额度不足",
        ),
        300..=399 => UiError::new(
            "The API address redirects elsewhere. Enter the final address",
            "接口地址发生跳转，请填写最终地址",
        ),
        500..=599 => UiError::new("The AI service is unavailable", "AI 服务暂时不可用"),
        _ => UiError::new("The AI service rejected the request", "AI 服务拒绝了请求"),
    };
    let message = serde_json::from_slice::<Value>(body)
        .ok()
        .and_then(|v| {
            let error = &v["error"];
            error["message"]
                .as_str()
                .or(error.as_str())
                .or(v["message"].as_str())
                .map(str::to_owned)
        })
        .unwrap_or_default();
    let message: String = key
        .map_or(message.clone(), |key| {
            message.replace(key.expose(), "[redacted]")
        })
        .chars()
        .filter(|c| !super::safety::is_hidden(*c))
        .take(160)
        .collect();
    let message = super::safety::redact(&message);
    if message.is_empty() {
        error.with_detail(format!("HTTP {}", status.as_u16()))
    } else {
        error.with_detail(format!("HTTP {} · {message}", status.as_u16()))
    }
}

impl Provider for HttpProvider {
    fn complete(&self, system: &str, user: &str) -> Reply<String> {
        if self.endpoint.service == Service::Anthropic {
            let body = json!({
                "model": self.endpoint.model,
                "max_tokens": 4096,
                "system": system,
                "messages": [{"role": "user", "content": user}],
            });
            let reply = self.send(
                self.client
                    .post(format!("{}/messages", self.endpoint.base))
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(body.to_string()),
            );
            return Box::pin(async move { claude_text(&reply.await?) });
        }
        let body = json!({
            "model": self.endpoint.model,
            "messages": [
                {"role": "system", "content": system},
                {"role": "user", "content": user},
            ],
            "stream": false,
        });
        let reply = self.send(
            self.client
                .post(format!("{}/chat/completions", self.endpoint.base))
                .header(header::CONTENT_TYPE, "application/json")
                .body(body.to_string()),
        );
        Box::pin(async move {
            reply.await?["choices"][0]["message"]["content"]
                .as_str()
                .map(str::to_owned)
                .ok_or_else(unreadable)
        })
    }

    fn models(&self) -> Reply<Vec<String>> {
        let path = if self.endpoint.service == Service::Anthropic {
            "models?limit=500"
        } else {
            "models"
        };
        let reply = self.send(self.client.get(format!("{}/{path}", self.endpoint.base)));
        Box::pin(async move {
            let reply = reply.await?;
            let mut names: Vec<String> = reply["data"]
                .as_array()
                .ok_or_else(unreadable)?
                .iter()
                .filter_map(|m| m["id"].as_str())
                .filter(|id| id.len() <= 200 && !id.chars().any(super::safety::is_hidden))
                .map(str::to_owned)
                .collect();
            names.sort();
            names.truncate(500);
            Ok(names)
        })
    }
}

fn claude_text(reply: &Value) -> Result<String, UiError> {
    // Never offer a partial command after truncation or refusal.
    if reply["stop_reason"] != "end_turn" {
        return Err(UiError::new(
            "Claude did not finish the response",
            "Claude 未完整返回结果",
        ));
    }
    let mut text = String::new();
    for block in reply["content"].as_array().ok_or_else(unreadable)? {
        if block["type"] == "text" {
            text.push_str(block["text"].as_str().ok_or_else(unreadable)?);
        }
    }
    if text.trim().is_empty() {
        return Err(unreadable());
    }
    Ok(text)
}
