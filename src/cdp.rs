use anyhow::{Context, Result, anyhow, bail};
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

pub struct Browser {
    socket: WebSocketStream<MaybeTlsStream<TcpStream>>,
    next_id: u64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    pub target_id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub title: String,
    pub url: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct VersionInfo {
    web_socket_debugger_url: String,
}

impl Browser {
    pub async fn connect(debugger: &str) -> Result<Self> {
        let info: VersionInfo = reqwest::get(format!("{debugger}/json/version"))
            .await
            .with_context(|| format!("Steam debugger is not reachable at {debugger}"))?
            .json()
            .await
            .context("Steam debugger sent an unexpected answer")?;
        let (socket, _) = tokio_tungstenite::connect_async(&info.web_socket_debugger_url)
            .await
            .context("cannot open the Steam debugger socket")?;
        Ok(Self { socket, next_id: 0 })
    }

    pub async fn pages(&mut self) -> Result<Vec<Page>> {
        let result = self.call("Target.getTargets", json!({}), None).await?;
        let targets: Vec<Page> = serde_json::from_value(result["targetInfos"].clone())
            .context("Steam sent an unexpected window list")?;
        Ok(targets.into_iter().filter(|t| t.kind == "page").collect())
    }

    pub async fn attach(&mut self, target_id: &str) -> Result<String> {
        let params = json!({ "targetId": target_id, "flatten": true });
        let result = self.call("Target.attachToTarget", params, None).await?;
        result["sessionId"]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| anyhow!("Steam did not open a session for window {target_id}"))
    }

    pub async fn evaluate(&mut self, session: &str, expression: &str) -> Result<Value> {
        let params = json!({ "expression": expression, "returnByValue": true });
        let result = self.call("Runtime.evaluate", params, Some(session)).await?;
        if let Some(details) = result.get("exceptionDetails") {
            bail!(
                "script failed in Steam: {}",
                details["exception"]["description"]
            );
        }
        Ok(result["result"]["value"].clone())
    }

    pub async fn send(&mut self, session: &str, method: &str, params: Value) -> Result<Value> {
        self.call(method, params, Some(session)).await
    }

    pub async fn next_event(&mut self) -> Result<Value> {
        while let Some(message) = self.socket.next().await {
            let Message::Text(text) = message? else {
                continue;
            };
            let event: Value = serde_json::from_str(&text)?;
            if event.get("method").is_some() {
                return Ok(event);
            }
        }
        bail!("Steam closed the debugger socket")
    }

    async fn call(&mut self, method: &str, params: Value, session: Option<&str>) -> Result<Value> {
        self.next_id += 1;
        let id = self.next_id;
        let request = match session {
            Some(session) => {
                json!({ "id": id, "method": method, "params": params, "sessionId": session })
            }
            None => json!({ "id": id, "method": method, "params": params }),
        };
        self.socket.send(Message::text(request.to_string())).await?;
        while let Some(message) = self.socket.next().await {
            let Message::Text(text) = message? else {
                continue;
            };
            let reply: Value = serde_json::from_str(&text)?;
            if reply["id"].as_u64() != Some(id) {
                continue;
            }
            if let Some(error) = reply.get("error") {
                bail!("{method} failed: {}", error["message"]);
            }
            return Ok(reply["result"].clone());
        }
        bail!("Steam closed the debugger socket")
    }
}
