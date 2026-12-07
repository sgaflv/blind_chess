//! A tiny MCP server (streamable HTTP transport, JSON responses only) so an
//! AI agent can watch the game and talk to the player.
//!
//! Listens on 127.0.0.1 only. Connect e.g. Claude Code with:
//!   claude mcp add --transport http blind-chess http://127.0.0.1:8765/mcp
//!
//! The UI thread publishes the game state and turn events into a `Bridge`;
//! connection threads read them and queue the agent's messages back.

use serde_json::{Value, json};
use std::collections::VecDeque;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

pub const DEFAULT_PORT: u16 = 8765;

const INSTRUCTIONS: &str = "You are a friendly chess coach watching a human (often a child) play against a \
computer opponent in the Blind Chess app. Loop: call wait_for_turn, then send ONE short, encouraging, \
educational comment with say (praise good moves, gently explain mistakes, warn about threatened pieces, \
or challenge the player to find a strong move without giving it away). Keep comments under 200 characters. \
Write in the player's language if they or the user asked for one (e.g. Russian): the game shows Latin, \
Cyrillic and Greek text, but not emoji. Use standard move notation (e.g. Nf3) or describe moves in words. \
The built-in coach (English only) also comments; call set_builtin_coach(false) if you want to be the only coach.";

/// Messages from the agent to the UI.
pub enum Inbox {
    Say(String),
    BuiltinCoach(bool),
}

#[derive(Default)]
struct State {
    snapshot: Value,
    events: VecDeque<Value>,
    inbox: Vec<Inbox>,
    last_request: Option<Instant>,
}

#[derive(Default)]
pub struct Bridge {
    state: Mutex<State>,
    changed: Condvar,
}

impl Bridge {
    pub fn set_snapshot(&self, snapshot: Value) {
        self.state.lock().unwrap().snapshot = snapshot;
    }

    pub fn push_event(&self, event: Value) {
        let mut st = self.state.lock().unwrap();
        st.events.push_back(event);
        // Keep only recent events if no agent is listening.
        while st.events.len() > 20 {
            st.events.pop_front();
        }
        self.changed.notify_all();
    }

    pub fn take_inbox(&self) -> Vec<Inbox> {
        std::mem::take(&mut self.state.lock().unwrap().inbox)
    }

    /// True if an agent has talked to us recently.
    pub fn agent_connected(&self) -> bool {
        self.state.lock().unwrap().last_request.is_some_and(|t| t.elapsed() < Duration::from_secs(150))
    }

    fn wait_for_event(&self, timeout: Duration) -> Option<Value> {
        let deadline = Instant::now() + timeout;
        let mut st = self.state.lock().unwrap();
        loop {
            if let Some(e) = st.events.pop_front() {
                return Some(e);
            }
            let now = Instant::now();
            if now >= deadline {
                return None;
            }
            st = self.changed.wait_timeout(st, deadline - now).unwrap().0;
            st.last_request = Some(Instant::now());
        }
    }
}

pub fn serve(bridge: Arc<Bridge>, port: u16) -> io::Result<()> {
    let listener = TcpListener::bind(("127.0.0.1", port))?;
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let bridge = bridge.clone();
            thread::spawn(move || {
                let _ = handle_connection(stream, &bridge);
            });
        }
    });
    Ok(())
}

fn handle_connection(stream: TcpStream, bridge: &Bridge) -> io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut writer = stream;
    loop {
        let mut request_line = String::new();
        if reader.read_line(&mut request_line)? == 0 {
            return Ok(());
        }
        let mut parts = request_line.split_whitespace();
        let method = parts.next().unwrap_or("").to_owned();
        let path = parts.next().unwrap_or("").to_owned();

        let mut content_length = 0;
        let mut origin = None;
        let mut close = false;
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line)? == 0 {
                return Ok(());
            }
            let line = line.trim_end();
            if line.is_empty() {
                break;
            }
            if let Some((name, value)) = line.split_once(':') {
                match name.trim().to_ascii_lowercase().as_str() {
                    "content-length" => content_length = value.trim().parse().unwrap_or(0),
                    "origin" => origin = Some(value.trim().to_owned()),
                    "connection" => close = value.trim().eq_ignore_ascii_case("close"),
                    _ => {}
                }
            }
        }
        let mut body = vec![0; content_length.min(1 << 20)];
        reader.read_exact(&mut body)?;

        // Block browser pages on other sites from talking to us (DNS rebinding).
        let origin_ok = origin.as_deref().is_none_or(|o| {
            ["http://localhost", "http://127.0.0.1"].iter().any(|ok| o == *ok || o.starts_with(&format!("{ok}:")))
        });
        let (status, response) = if !origin_ok {
            ("403 Forbidden", None)
        } else if path.split('?').next() != Some("/mcp") {
            ("404 Not Found", None)
        } else if method != "POST" {
            ("405 Method Not Allowed", None)
        } else {
            bridge.state.lock().unwrap().last_request = Some(Instant::now());
            match serde_json::from_slice::<Value>(&body) {
                Ok(Value::Array(batch)) => {
                    let out: Vec<Value> = batch.iter().filter_map(|m| handle_message(m, bridge)).collect();
                    if out.is_empty() { ("202 Accepted", None) } else { ("200 OK", Some(Value::Array(out))) }
                }
                Ok(msg) => match handle_message(&msg, bridge) {
                    Some(r) => ("200 OK", Some(r)),
                    None => ("202 Accepted", None),
                },
                Err(e) => ("400 Bad Request", Some(rpc_error(Value::Null, -32700, &format!("parse error: {e}")))),
            }
        };
        let body = response.map(|v| v.to_string()).unwrap_or_default();
        let mut head = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\n", body.len());
        if !body.is_empty() {
            head.push_str("Content-Type: application/json\r\n");
        }
        if status.starts_with("405") {
            head.push_str("Allow: POST\r\n");
        }
        if close {
            head.push_str("Connection: close\r\n");
        }
        head.push_str("\r\n");
        head.push_str(&body);
        writer.write_all(head.as_bytes())?;
        writer.flush()?;
        if close {
            return Ok(());
        }
    }
}

fn rpc_error(id: Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}

/// Handles one JSON-RPC message; returns None for notifications.
pub fn handle_message(msg: &Value, bridge: &Bridge) -> Option<Value> {
    let id = msg.get("id")?.clone();
    let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
    let params = msg.get("params").cloned().unwrap_or(Value::Null);
    let result = match method {
        "initialize" => {
            let version = params.get("protocolVersion").and_then(Value::as_str).unwrap_or("2025-06-18");
            json!({
                "protocolVersion": version,
                "capabilities": {"tools": {"listChanged": false}},
                "serverInfo": {"name": "blind-chess", "version": env!("CARGO_PKG_VERSION")},
                "instructions": INSTRUCTIONS,
            })
        }
        "ping" => json!({}),
        "tools/list" => json!({"tools": tool_list()}),
        "tools/call" => {
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or(json!({}));
            match call_tool(name, &args, bridge) {
                Ok(v) => json!({"content": [{"type": "text", "text": v}], "isError": false}),
                Err(e) => json!({"content": [{"type": "text", "text": e}], "isError": true}),
            }
        }
        _ => return Some(rpc_error(id, -32601, &format!("method not found: {method}"))),
    };
    Some(json!({"jsonrpc": "2.0", "id": id, "result": result}))
}

fn tool_list() -> Value {
    json!([
        {
            "name": "get_game_state",
            "description": "Current game: FEN, a text board, the move list, whose turn it is, the difficulty level, the engine's evaluation and suggestion for the player, and recent coach comments.",
            "inputSchema": {"type": "object", "properties": {}},
        },
        {
            "name": "wait_for_turn",
            "description": "Waits until the next game event and returns it. Events: 'turn' (the player moved and the computer replied, with the engine's judgement of the player's move, the reply, and the new position), 'game_over', 'new_game', 'undo'. Returns {\"type\":\"timeout\"} if nothing happened in time; just call it again.",
            "inputSchema": {
                "type": "object",
                "properties": {"timeout_seconds": {"type": "integer", "minimum": 1, "maximum": 120, "default": 50}},
            },
        },
        {
            "name": "say",
            "description": "Shows a short comment to the player in the game's coach panel (up to ~300 characters). Any language in Latin, Cyrillic (e.g. Russian) or Greek script; emoji are not displayed.",
            "inputSchema": {
                "type": "object",
                "properties": {"message": {"type": "string"}},
                "required": ["message"],
            },
        },
        {
            "name": "set_builtin_coach",
            "description": "Turns the game's built-in rule-based commentary on or off (e.g. off when the agent does all the coaching).",
            "inputSchema": {
                "type": "object",
                "properties": {"enabled": {"type": "boolean"}},
                "required": ["enabled"],
            },
        },
    ])
}

fn call_tool(name: &str, args: &Value, bridge: &Bridge) -> Result<String, String> {
    match name {
        "get_game_state" => Ok(pretty(&bridge.state.lock().unwrap().snapshot)),
        "wait_for_turn" => {
            let secs = args.get("timeout_seconds").and_then(Value::as_u64).unwrap_or(50).clamp(1, 120);
            Ok(match bridge.wait_for_event(Duration::from_secs(secs)) {
                Some(event) => pretty(&event),
                None => json!({"type": "timeout"}).to_string(),
            })
        }
        "say" => {
            let message = args.get("message").and_then(Value::as_str).ok_or("missing 'message'")?;
            let message = message.trim();
            if message.is_empty() {
                return Err("empty message".into());
            }
            bridge.state.lock().unwrap().inbox.push(Inbox::Say(message.chars().take(400).collect()));
            Ok("shown to the player".into())
        }
        "set_builtin_coach" => {
            let enabled = args.get("enabled").and_then(Value::as_bool).ok_or("missing 'enabled'")?;
            bridge.state.lock().unwrap().inbox.push(Inbox::BuiltinCoach(enabled));
            Ok(format!("built-in coach {}", if enabled { "enabled" } else { "disabled" }))
        }
        _ => Err(format!("unknown tool: {name}")),
    }
}

fn pretty(v: &Value) -> String {
    serde_json::to_string_pretty(v).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initialize_and_list_tools() {
        let b = Bridge::default();
        let init = handle_message(&json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}), &b).unwrap();
        assert_eq!(init["result"]["protocolVersion"], "2025-06-18");
        assert!(handle_message(&json!({"jsonrpc":"2.0","method":"notifications/initialized"}), &b).is_none());
        let list = handle_message(&json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}), &b).unwrap();
        assert_eq!(list["result"]["tools"].as_array().unwrap().len(), 4);
    }

    #[test]
    fn say_reaches_inbox_and_events_are_delivered() {
        let b = Bridge::default();
        let r = handle_message(
            &json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"say","arguments":{"message":"Nice!"}}}),
            &b,
        )
        .unwrap();
        assert_eq!(r["result"]["isError"], false);
        assert!(matches!(b.take_inbox().as_slice(), [Inbox::Say(m)] if m == "Nice!"));

        b.push_event(json!({"type": "turn"}));
        let r = handle_message(
            &json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"wait_for_turn","arguments":{"timeout_seconds":1}}}),
            &b,
        )
        .unwrap();
        assert!(r["result"]["content"][0]["text"].as_str().unwrap().contains("turn"));
    }
}

#[cfg(test)]
mod http_tests {
    use super::*;

    fn post(port: u16, body: &str, origin: Option<&str>) -> String {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        let origin = origin.map_or(String::new(), |o| format!("Origin: {o}\r\n"));
        write!(s, "POST /mcp HTTP/1.1\r\nHost: x\r\n{origin}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
        let mut response = String::new();
        s.read_to_string(&mut response).unwrap();
        response
    }

    #[test]
    fn serves_json_rpc_over_http() {
        let port = 18_765;
        let bridge = Arc::new(Bridge::default());
        bridge.set_snapshot(json!({"fen": "test-fen"}));
        serve(bridge, port).unwrap();
        let r = post(port, r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"get_game_state"}}"#, None);
        assert!(r.starts_with("HTTP/1.1 200"), "{r}");
        assert!(r.contains("test-fen"));
        let r = post(port, r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#, None);
        assert!(r.starts_with("HTTP/1.1 202"), "{r}");
        let r = post(port, r#"{"jsonrpc":"2.0","id":2,"method":"ping"}"#, Some("http://evil.example"));
        assert!(r.starts_with("HTTP/1.1 403"), "{r}");
    }
}
