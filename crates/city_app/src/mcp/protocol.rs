//! JSON-RPC 2.0 y lo que hace falta de MCP: `initialize`, `ping`, `tools/list` y `tools/call`. No sabe
//! nada de HTTP ni del juego: recibe el cuerpo de un mensaje y dice qué se contesta.
//!
//! Se hablan las revisiones del protocolo que empiezan con `initialize`. La de 2026-07-28, sin saludo,
//! no: a quien la pida se le contesta un 400 y, según la propia norma, prueba con las de antes.

use super::commands::{Code, Outcome, ToolError};
use super::schema::Args;
use super::tools::{self, Tool};
use base64::Engine;
use gameplay::settings::McpLevel;
use serde_json::{json, Map, Value};

/// De la más nueva a la más vieja. En la de 2025-03-26 hay que admitir varios mensajes juntos: no se ofrece.
pub const VERSIONS: [&str; 2] = ["2025-11-25", "2025-06-18"];

pub const PARSE_ERROR: i64 = -32700;
pub const INVALID_REQUEST: i64 = -32600;
pub const METHOD_NOT_FOUND: i64 = -32601;
pub const INVALID_PARAMS: i64 = -32602;
pub const INTERNAL_ERROR: i64 = -32603;

const INSTRUCTIONS: &str = "Consulta y maneja la partida de Open City que está abierta en este PC. \
Empieza por get_state. Las posiciones van en metros: x hacia el este, z hacia el sur, y hacia arriba. \
Los ángulos van en grados. Los identificadores de coches y personas valen mientras existan: si uno da \
E_NOT_FOUND, vuelve a buscar con find_entities. Solo se ven las herramientas del nivel elegido en \
Ajustes → Servidor MCP.";

/// Lo que se contesta.
#[derive(Debug, Clone, PartialEq)]
pub enum Reply {
    Answer(Value),
    /// Avisos y respuestas: recibido, sin nada que decir.
    Accepted,
    /// No es un mensaje que se pueda atender.
    Refused(Value),
}

pub fn error(id: Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn result(id: Value, result: Value) -> Reply {
    Reply::Answer(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
}

/// Atiende un mensaje. `level` es el nivel elegido en los ajustes y `ask`, cómo se le pide algo al juego.
pub fn answer(body: &[u8], level: McpLevel, ask: impl FnOnce(&'static Tool, Args) -> Outcome) -> Reply {
    let refuse = |code, why| Reply::Refused(error(Value::Null, code, why));
    let Ok(message) = serde_json::from_slice::<Value>(body) else {
        return refuse(PARSE_ERROR, "El cuerpo no es JSON");
    };
    let Value::Object(mut message) = message else {
        return refuse(INVALID_REQUEST, "Tiene que ser un solo mensaje JSON-RPC");
    };
    if message.get("jsonrpc") != Some(&json!("2.0")) {
        return refuse(INVALID_REQUEST, "Falta \"jsonrpc\": \"2.0\"");
    }
    let id = message.remove("id");
    let method = match message.remove("method") {
        Some(Value::String(m)) => m,
        // La respuesta a algo que este servidor nunca pregunta.
        None if message.contains_key("result") || message.contains_key("error") => return Reply::Accepted,
        _ => return refuse(INVALID_REQUEST, "Falta el método"),
    };
    // Un aviso no espera respuesta, y por eso tampoco puede cambiar nada.
    let Some(id) = id else { return Reply::Accepted };
    if !(id.is_string() || id.is_number()) {
        return refuse(INVALID_REQUEST, "El id tiene que ser un texto o un número");
    }
    let fail = |code, why: &str| Reply::Answer(error(id.clone(), code, why));
    let params = match message.remove("params") {
        None | Some(Value::Null) => Map::new(),
        Some(Value::Object(o)) => o,
        Some(_) => return fail(INVALID_PARAMS, "Los parámetros tienen que ser un objeto"),
    };
    match method.as_str() {
        "initialize" => match params.get("protocolVersion").and_then(Value::as_str) {
            Some(asked) => result(id, hello(asked)),
            None => fail(INVALID_PARAMS, "Falta protocolVersion"),
        },
        "ping" => result(id, json!({})),
        // Caben todas en una página: no se ha dado ningún cursor.
        "tools/list" if params.get("cursor").is_some_and(|c| !c.is_null()) => fail(INVALID_PARAMS, "Ese cursor no existe"),
        "tools/list" => result(id, json!({ "tools": tools::allowed(level).map(Tool::describe).collect::<Vec<_>>() })),
        "tools/call" => {
            let Some(name) = params.get("name").and_then(Value::as_str) else { return fail(INVALID_PARAMS, "Falta el nombre de la herramienta") };
            let Some(tool) = tools::find(name) else { return fail(INVALID_PARAMS, "No existe esa herramienta") };
            let outcome = call(tool, params.get("arguments").cloned().unwrap_or(Value::Null), level, ask);
            // Sin los argumentos: solo qué se ha pedido y cómo ha ido.
            bevy::log::info!("mcp: {} (nivel {}): {}", tool.name, level.key(), outcome.as_ref().map_or_else(|e| e.code.key(), |_| "bien"));
            result(id, content(&outcome))
        }
        _ => fail(METHOD_NOT_FOUND, "Ese método no existe"),
    }
}

fn hello(asked: &str) -> Value {
    json!({
        "protocolVersion": VERSIONS.iter().find(|v| **v == asked).unwrap_or(&VERSIONS[0]),
        "capabilities": { "tools": {} },
        "serverInfo": { "name": "open-city", "title": "Open City", "version": env!("CARGO_PKG_VERSION") },
        "instructions": INSTRUCTIONS,
    })
}

fn call(tool: &'static Tool, given: Value, level: McpLevel, ask: impl FnOnce(&'static Tool, Args) -> Outcome) -> Outcome {
    if tool.level > level {
        return Err(ToolError::new(Code::Permission, "Herramienta no permitida con el nivel actual").with(json!({ "needs": tool.level.key(), "level": level.key() })));
    }
    let args = Args::check(tool.params, given).map_err(|why| ToolError::new(Code::InvalidParams, why))?;
    ask(tool, args)
}

/// Lo que ve el agente: el texto y, si la hay, la imagen.
fn content(outcome: &Outcome) -> Value {
    let (text, png) = match outcome {
        Ok(s) => (s.to_json(), s.png.as_ref()),
        Err(e) => (e.to_json(), None),
    };
    let mut content = vec![json!({ "type": "text", "text": text.to_string() })];
    if let Some(png) = png {
        content.push(json!({ "type": "image", "mimeType": "image/png", "data": base64::engine::general_purpose::STANDARD.encode(png) }));
    }
    json!({ "content": content, "isError": outcome.is_err() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcp::commands::Success;

    fn nobody(tool: &'static Tool, _: Args) -> Outcome {
        panic!("{} no tenía que llegar al juego", tool.name)
    }

    fn say(level: McpLevel, message: Value) -> Reply {
        answer(message.to_string().as_bytes(), level, nobody)
    }

    fn answered(r: Reply) -> Value {
        let Reply::Answer(v) = r else { panic!("sin respuesta: {r:?}") };
        assert_eq!(v["jsonrpc"], "2.0");
        v
    }

    fn code(r: Reply) -> i64 {
        let (Reply::Answer(v) | Reply::Refused(v)) = r else { panic!("sin error: {r:?}") };
        v["error"]["code"].as_i64().unwrap_or_else(|| panic!("sin error: {v}"))
    }

    /// Lo que dice una herramienta: el texto, ya leído, y si es un error.
    fn told(v: &Value) -> (Value, bool) {
        (serde_json::from_str(v["result"]["content"][0]["text"].as_str().unwrap()).unwrap(), v["result"]["isError"].as_bool().unwrap())
    }

    #[test]
    fn saying_hello_agrees_on_a_version() {
        for (asked, agreed) in [("2025-06-18", "2025-06-18"), ("2025-11-25", "2025-11-25"), ("2024-11-05", "2025-11-25"), ("2026-07-28", "2025-11-25")] {
            let v = answered(say(McpLevel::Read, json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": asked, "capabilities": {}, "clientInfo": { "name": "x", "version": "1" } } })));
            assert_eq!((&v["id"], v["result"]["protocolVersion"].as_str()), (&json!(1), Some(agreed)));
            assert_eq!(v["result"]["capabilities"], json!({ "tools": {} }));
            assert_eq!((v["result"]["serverInfo"]["name"].as_str(), v["result"]["serverInfo"]["version"].as_str()), (Some("open-city"), Some(env!("CARGO_PKG_VERSION"))));
            assert!(v["result"]["instructions"].as_str().unwrap().contains("get_state"));
        }
        assert_eq!(code(say(McpLevel::Read, json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize" }))), INVALID_PARAMS);
    }

    #[test]
    fn notices_and_answers_are_only_acknowledged() {
        for m in [
            json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
            json!({ "jsonrpc": "2.0", "method": "notifications/cancelled", "params": { "requestId": 1 } }),
            json!({ "jsonrpc": "2.0", "id": 3, "result": {} }),
            // Sin id no hay a quién contestar: no se hace.
            json!({ "jsonrpc": "2.0", "method": "tools/call", "params": { "name": "get_state" } }),
        ] {
            assert_eq!(say(McpLevel::Admin, m.clone()), Reply::Accepted, "{m}");
        }
    }

    #[test]
    fn ping_answers_with_the_same_id() {
        let v = answered(say(McpLevel::Read, json!({ "jsonrpc": "2.0", "id": "abc", "method": "ping" })));
        assert_eq!(v, json!({ "jsonrpc": "2.0", "id": "abc", "result": {} }));
    }

    #[test]
    fn each_mistake_has_its_code() {
        assert_eq!(code(answer(b"{no", McpLevel::Read, nobody)), PARSE_ERROR);
        assert_eq!(code(answer(b"\xff\xfe", McpLevel::Read, nobody)), PARSE_ERROR);
        for bad in [json!([]), json!([{ "jsonrpc": "2.0", "id": 1, "method": "ping" }]), json!("ping"), json!({ "id": 1, "method": "ping" }), json!({ "jsonrpc": "1.0", "id": 1, "method": "ping" }), json!({ "jsonrpc": "2.0", "id": 1 }), json!({ "jsonrpc": "2.0", "id": 1, "method": 4 }), json!({ "jsonrpc": "2.0", "id": null, "method": "ping" }), json!({ "jsonrpc": "2.0", "id": {}, "method": "ping" })] {
            let r = say(McpLevel::Read, bad.clone());
            assert!(matches!(r, Reply::Refused(_)), "{bad}");
            assert_eq!(code(r), INVALID_REQUEST, "{bad}");
        }
        let ask = |method: &str, params: Value| code(say(McpLevel::Admin, json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params })));
        assert_eq!(ask("resources/list", json!({})), METHOD_NOT_FOUND);
        assert_eq!(ask("server/discover", json!({})), METHOD_NOT_FOUND);
        assert_eq!(ask("ping", json!([1])), INVALID_PARAMS);
        assert_eq!(ask("tools/list", json!({ "cursor": "2" })), INVALID_PARAMS);
        assert_eq!(ask("tools/call", json!({})), INVALID_PARAMS);
        assert_eq!(ask("tools/call", json!({ "name": "rm_rf" })), INVALID_PARAMS);
    }

    #[test]
    fn each_level_sees_its_tools_and_the_ones_below() {
        let list = |level| -> Vec<String> {
            let v = answered(say(level, json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" })));
            v["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap().to_owned()).collect()
        };
        let lists = McpLevel::ALL.map(list);
        for pair in lists.windows(2) {
            assert!(pair[0].len() < pair[1].len() && pair[0].iter().all(|t| pair[1].contains(t)));
        }
        assert!(lists[0].contains(&"get_state".into()) && !lists[0].contains(&"teleport_player".into()));
        assert!(lists[1].contains(&"teleport_player".into()) && !lists[1].contains(&"spawn_vehicle".into()));
        assert!(lists[2].contains(&"spawn_vehicle".into()) && !lists[2].contains(&"set_time_scale".into()));
        assert!(lists[3].contains(&"set_time_scale".into()));
    }

    #[test]
    fn a_tool_above_the_level_is_not_run() {
        let call = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "teleport_player", "arguments": { "x": 0, "z": 0 } } });
        let (told, failed) = told(&answered(say(McpLevel::Read, call)));
        assert!(failed);
        assert_eq!((told["ok"].as_bool(), told["error"]["code"].as_str()), (Some(false), Some("E_PERMISSION")));
        assert_eq!(told["error"]["message"], "Herramienta no permitida con el nivel actual");
        assert_eq!(told["error"]["details"], json!({ "needs": "jugador", "level": "lectura" }));
    }

    #[test]
    fn wrong_arguments_do_not_reach_the_game() {
        for args in [json!({ "x": 0 }), json!({ "x": "a", "z": 0 }), json!({ "x": 0, "z": 0, "w": 1 }), json!([0, 0])] {
            let (told, failed) = told(&answered(say(McpLevel::Admin, json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "teleport_player", "arguments": args } }))));
            assert!(failed);
            assert_eq!(told["error"]["code"], "E_INVALID_PARAMS", "{args}");
        }
    }

    #[test]
    fn what_the_game_says_comes_back_as_text_and_image() {
        let call = json!({ "jsonrpc": "2.0", "id": 9, "method": "tools/call", "params": { "name": "get_state" } });
        let ask = |out: Outcome| answered(answer(call.to_string().as_bytes(), McpLevel::Read, |tool, args| { assert_eq!((tool.name, args), ("get_state", Args::default())); out }));
        let v = ask(Ok(Success { data: json!({ "hp": 3 }), message: "bien".into(), png: Some(vec![1, 2, 3]) }));
        assert_eq!(told(&v), (json!({ "ok": true, "data": { "hp": 3 }, "message": "bien" }), false));
        assert_eq!(v["result"]["content"][1], json!({ "type": "image", "mimeType": "image/png", "data": "AQID" }));
        let v = ask(Err(ToolError::new(Code::NoGame, "No hay partida")));
        assert_eq!(told(&v), (json!({ "ok": false, "error": { "code": "E_NO_GAME", "message": "No hay partida" } }), true));
    }
}
