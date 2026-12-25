use async_trait::async_trait;
use noti_core::{Message, NotiError, NotifyProvider, ParamDef, ProviderConfig, SendResponse};
use reqwest::Client;
use serde_json::json;

/// Faraz SMS provider (Iran).
///
/// Sends SMS messages via the Faraz SMS REST API.
/// Popular SMS gateway in Iran.
pub struct FarazSmsProvider {
    client: Client,
}

impl FarazSmsProvider {
    pub fn new(client: Client) -> Self {
        Self { client }
    }
}

/// Build the Faraz SMS simple-send JSON body from the OpenAPI contract.
fn simple_sms_body(text: &str, recipient: &str, line_number: &str) -> serde_json::Value {
    json!({
        "text": text,
        "recipients": [recipient],
        "line_number": line_number,
        "number_format": "english",
    })
}

#[async_trait]
impl NotifyProvider for FarazSmsProvider {
    fn name(&self) -> &str {
        "farazsms"
    }

    fn url_scheme(&self) -> &str {
        "farazsms"
    }

    fn description(&self) -> &str {
        "Faraz SMS gateway (Iran)"
    }

    fn example_url(&self) -> &str {
        "farazsms://<api_key>/<from>/<to>"
    }

    fn params(&self) -> Vec<ParamDef> {
        vec![
            ParamDef::required("api_key", "Faraz SMS API key").with_example("your-api-key"),
            ParamDef::required("to", "Recipient phone number").with_example("09121234567"),
            ParamDef::required("from", "Sender line number").with_example("3000505"),
        ]
    }

    async fn send(
        &self,
        message: &Message,
        config: &ProviderConfig,
    ) -> Result<SendResponse, NotiError> {
        self.validate_config(config)?;
        let api_key = config.require("api_key", "farazsms")?;
        let to = config.require("to", "farazsms")?;
        let from = config.require("from", "farazsms")?;

        let body_text = if let Some(ref title) = message.title {
            format!("{title}\n\n{}", message.text)
        } else {
            message.text.clone()
        };

        let url = "https://api.farazsms.com/ws/v1/sms/simple";
        let payload = simple_sms_body(&body_text, to, from);

        let resp = self
            .client
            .post(url)
            .header("Api-Key", api_key)
            .header("Accept", "application/json")
            .header("Content-Type", "application/json")
            .json(&payload)
            .send()
            .await
            .map_err(|e| NotiError::Network(e.to_string()))?;

        let status = resp.status().as_u16();
        let raw: serde_json::Value = resp
            .json()
            .await
            .map_err(|e| NotiError::Network(format!("failed to parse response: {e}")))?;

        let api_status = raw.get("status").and_then(|v| v.as_str()).unwrap_or("");
        let http_ok = (200..300).contains(&status);

        if http_ok && api_status != "error" {
            Ok(SendResponse::success("farazsms", "SMS sent via Faraz SMS")
                .with_status_code(status)
                .with_raw_response(raw))
        } else {
            let error = raw
                .get("message")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or("unknown error");
            Ok(
                SendResponse::failure("farazsms", format!("API error: {error}"))
                    .with_status_code(status)
                    .with_raw_response(raw),
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_simple_sms_body_uses_openapi_fields() {
        let body = simple_sms_body("Hello from test", "09121234567", "3000505");

        assert_eq!(body["text"], "Hello from test");
        assert_eq!(body["recipients"], json!(["09121234567"]));
        assert_eq!(body["line_number"], "3000505");
        assert_eq!(body["number_format"], "english");

        let keys: Vec<&str> = body
            .as_object()
            .expect("payload should be a JSON object")
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(keys.len(), 4);
        assert!(keys.contains(&"text"));
        assert!(keys.contains(&"recipients"));
        assert!(keys.contains(&"line_number"));
        assert!(keys.contains(&"number_format"));
        assert!(body.get("message").is_none());
        assert!(body.get("number").is_none());
    }
}
