//! El servidor HTTP, lo justo para MCP: un solo sitio, `POST /mcp`, solo en `127.0.0.1` y solo con el
//! token. Va en sus propios hilos y no toca el juego más que por la cola (`super::commands`).
//!
//! Cada conexión trae una petición y se cierra. Antes de leer el cuerpo se comprueba, por este orden:
//! que `Host` y `Origin` sean de este PC (una web ajena no puede hacerse pasar por uno de casa), la
//! ruta, el token, el método y el tamaño. El token no se escribe nunca en el registro ni en la
//! respuesta.

use super::commands::Desk;
use super::protocol::{self, Reply};
use bevy::log::{info, warn};
use gameplay::settings::{McpLevel, McpToken};
use serde_json::Value;
use std::io::{ErrorKind, Read, Write};
use std::net::{Ipv4Addr, Shutdown, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError, RwLock};
use std::time::{Duration, Instant};

pub const PATH: &str = "/mcp";
/// Lo más largo que puede ser el cuerpo y la cabecera (bytes).
pub const MAX_BODY: usize = 64 * 1024;
const MAX_HEAD: usize = 16 * 1024;
const MAX_HEADERS: usize = 64;
/// Conexiones a la vez, y peticiones por segundo una vez dentro.
const MAX_CONNECTIONS: usize = 8;
const PER_SECOND: f32 = 20.0;
/// Lo que se espera a que llegue una petición entera, y a que se lleven la respuesta.
const READ_FOR: Duration = Duration::from_secs(5);
const WRITE_FOR: Duration = Duration::from_secs(5);
/// Cada cuánto se mira si llega alguien o si hay que cerrar.
const LOOK_EVERY: Duration = Duration::from_millis(15);

/// Quién entra y qué puede hacer. Se cambia en marcha, sin volver a abrir el puerto.
#[derive(Clone, Copy, PartialEq)]
pub struct Access {
    pub token: McpToken,
    pub level: McpLevel,
}

struct Shared {
    port: u16,
    access: RwLock<Access>,
    desk: Desk,
    open: AtomicUsize,
    pace: Mutex<Pace>,
    stop: AtomicBool,
}

/// Servidor en marcha. Al soltarlo se cierra y deja libre el puerto.
pub struct Server {
    shared: Arc<Shared>,
    listening: Option<std::thread::JoinHandle<()>>,
}

impl Server {
    /// Abre el puerto. Con `0` lo elige el sistema, para las pruebas.
    pub fn start(port: u16, access: Access, desk: Desk) -> std::io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
        listener.set_nonblocking(true)?;
        let port = listener.local_addr()?.port();
        let shared = Arc::new(Shared { port, access: RwLock::new(access), desk, open: AtomicUsize::new(0), pace: Mutex::new(Pace::new(Instant::now())), stop: AtomicBool::new(false) });
        let own = shared.clone();
        let listening = std::thread::Builder::new().name("mcp".into()).spawn(move || listen(&listener, &own))?;
        Ok(Self { shared, listening: Some(listening) })
    }

    pub fn port(&self) -> u16 {
        self.shared.port
    }

    pub fn allow(&self, access: Access) {
        *self.shared.access.write().unwrap_or_else(PoisonError::into_inner) = access;
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Release);
        if let Some(l) = self.listening.take() {
            let _ = l.join();
        }
    }
}

fn listen(listener: &TcpListener, shared: &Arc<Shared>) {
    while !shared.stop.load(Ordering::Acquire) {
        match listener.accept() {
            Ok((stream, _)) => welcome(stream, shared),
            Err(e) if e.kind() == ErrorKind::WouldBlock => std::thread::sleep(LOOK_EVERY),
            Err(e) => {
                warn!("mcp: conexión perdida: {}", e.kind());
                std::thread::sleep(LOOK_EVERY);
            }
        }
    }
}

/// Cuenta una conexión mientras dura, acabe como acabe.
struct Seat(Arc<Shared>);

impl Drop for Seat {
    fn drop(&mut self) {
        self.0.open.fetch_sub(1, Ordering::AcqRel);
    }
}

fn welcome(mut stream: TcpStream, shared: &Arc<Shared>) {
    // En Windows hereda del puerto el no esperar.
    let ready = stream.set_nonblocking(false).and_then(|()| stream.set_write_timeout(Some(WRITE_FOR))).and_then(|()| stream.set_nodelay(true));
    if ready.is_err() {
        return;
    }
    let taken = shared.open.fetch_add(1, Ordering::AcqRel);
    let seat = Seat(shared.clone());
    if taken >= MAX_CONNECTIONS {
        let _ = Answer::error(503, "Demasiadas conexiones a la vez").send(&mut stream);
        return;
    }
    // Si no se puede abrir el hilo, la conexión se cierra sola.
    let _ = std::thread::Builder::new().name("mcp-peticion".into()).spawn(move || {
        let answer = attend(&mut stream, &seat.0);
        if let Some(answer) = answer
            && answer.send(&mut stream).is_ok()
        {
            let_go(&mut stream);
        }
    });
}

/// Cierra sin que se pierda la respuesta: si queda algo por leer, el sistema cortaría de golpe.
fn let_go(stream: &mut TcpStream) {
    let _ = stream.shutdown(Shutdown::Write);
    let _ = stream.set_read_timeout(Some(Duration::from_millis(200)));
    let mut rest = [0; 4096];
    for _ in 0..64 {
        if !matches!(stream.read(&mut rest), Ok(n) if n > 0) {
            break;
        }
    }
}

/// Cubo que se llena a [`PER_SECOND`] y del que cada petición saca una.
struct Pace {
    left: f32,
    at: Instant,
}

impl Pace {
    fn new(at: Instant) -> Self {
        Self { left: PER_SECOND, at }
    }

    fn take(&mut self, now: Instant) -> bool {
        self.left = (self.left + now.saturating_duration_since(self.at).as_secs_f32() * PER_SECOND).min(PER_SECOND);
        self.at = now;
        let ok = self.left >= 1.0;
        if ok {
            self.left -= 1.0;
        }
        ok
    }
}

struct Answer {
    status: u16,
    /// Cabecera propia de ese resultado.
    extra: &'static str,
    body: Option<Value>,
}

impl Answer {
    fn new(status: u16, body: Option<Value>) -> Self {
        Self { status, extra: "", body }
    }

    /// Un error de HTTP, con el mismo texto dentro de un mensaje JSON-RPC sin id.
    fn error(status: u16, why: &str) -> Self {
        let code = if status >= 500 { protocol::INTERNAL_ERROR } else { protocol::INVALID_REQUEST };
        Self::new(status, Some(protocol::error(Value::Null, code, why)))
    }

    fn with(mut self, extra: &'static str) -> Self {
        self.extra = extra;
        self
    }

    fn send(&self, stream: &mut TcpStream) -> std::io::Result<()> {
        let body = self.body.as_ref().map(Value::to_string).unwrap_or_default();
        let kind = if self.body.is_some() { "Content-Type: application/json\r\n" } else { "" };
        let head = format!("HTTP/1.1 {} {}\r\n{kind}{}Content-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n", self.status, reason(self.status), self.extra, body.len());
        stream.write_all(head.as_bytes())?;
        stream.write_all(body.as_bytes())?;
        stream.flush()
    }
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        202 => "Accepted",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        408 => "Request Timeout",
        411 => "Length Required",
        413 => "Content Too Large",
        415 => "Unsupported Media Type",
        429 => "Too Many Requests",
        431 => "Request Header Fields Too Large",
        _ => "Service Unavailable",
    }
}

/// Lo que importa de la cabecera.
#[derive(Debug, Default, PartialEq)]
struct Head {
    method: String,
    path: String,
    host: Option<String>,
    origin: Option<String>,
    bearer: Option<String>,
    json: bool,
    version: Option<String>,
    length: Option<usize>,
    /// Pide permiso para mandar el cuerpo.
    expects: bool,
}

/// Lee la cabecera de `buf`. `None`: aún no ha llegado entera. Devuelve también lo que ocupa.
fn read_head(buf: &[u8]) -> Result<Option<(Head, usize)>, Answer> {
    let bad = |why| Answer::error(400, why);
    let mut headers = [httparse::EMPTY_HEADER; MAX_HEADERS];
    let mut request = httparse::Request::new(&mut headers);
    let used = match request.parse(buf) {
        Ok(httparse::Status::Complete(n)) => n,
        Ok(httparse::Status::Partial) => return Ok(None),
        Err(httparse::Error::TooManyHeaders) => return Err(Answer::error(431, "Demasiadas cabeceras")),
        Err(_) => return Err(bad("No es una petición HTTP")),
    };
    let mut head = Head { method: request.method.unwrap_or_default().into(), path: request.path.unwrap_or_default().into(), ..Head::default() };
    let (mut hosts, mut tokens) = (0, 0);
    for h in request.headers.iter() {
        let Ok(value) = std::str::from_utf8(h.value).map(str::trim) else { return Err(bad("Hay una cabecera que no es texto")) };
        let is = |name: &str| h.name.eq_ignore_ascii_case(name);
        if is("host") {
            hosts += 1;
            head.host = Some(value.into());
        } else if is("origin") {
            head.origin = Some(value.into());
        } else if is("authorization") {
            tokens += 1;
            head.bearer = value.split_once(' ').filter(|(scheme, _)| scheme.eq_ignore_ascii_case("bearer")).map(|(_, token)| token.trim().into());
        } else if is("content-type") {
            head.json = value.split(';').next().is_some_and(|t| t.trim().eq_ignore_ascii_case("application/json"));
        } else if is("mcp-protocol-version") {
            head.version = Some(value.into());
        } else if is("content-length") {
            let length = value.parse().map_err(|_| bad("Content-Length no es un número"))?;
            if head.length.is_some_and(|l| l != length) {
                return Err(bad("Hay dos Content-Length distintos"));
            }
            head.length = Some(length);
        } else if is("transfer-encoding") {
            return Err(Answer::error(411, "Hace falta Content-Length: no se admiten envíos a trozos"));
        } else if is("expect") {
            head.expects = value.eq_ignore_ascii_case("100-continue");
        }
    }
    if hosts > 1 || tokens > 1 {
        return Err(bad("Hay cabeceras repetidas"));
    }
    Ok(Some((head, used)))
}

/// ¿Es este PC, por este puerto?
fn is_home(host: &str, port: u16) -> bool {
    host.rsplit_once(':').is_some_and(|(name, p)| (name == "127.0.0.1" || name.eq_ignore_ascii_case("localhost")) && p.parse() == Ok(port))
}

/// Lo que se puede decir con solo la cabecera. `Err`: ya está contestado.
fn check(head: &Head, port: u16, access: &Access) -> Result<usize, Answer> {
    if !head.host.as_deref().is_some_and(|h| is_home(h, port)) {
        return Err(Answer::error(403, "Host no permitido"));
    }
    // Los agentes no lo mandan; un navegador, siempre que viene de otra web.
    if head.origin.as_deref().is_some_and(|o| !o.strip_prefix("http://").is_some_and(|o| is_home(o, port))) {
        return Err(Answer::error(403, "Origen no permitido"));
    }
    if head.path != PATH {
        return Err(Answer::error(404, "Aquí no hay nada: es /mcp"));
    }
    if !head.bearer.as_deref().is_some_and(|given| access.token.matches(given)) {
        return Err(Answer::error(401, "Falta el token o no es el bueno").with("WWW-Authenticate: Bearer\r\n"));
    }
    if head.method != "POST" {
        return Err(Answer::error(405, "Solo se admite POST").with("Allow: POST\r\n"));
    }
    if !head.json {
        return Err(Answer::error(415, "El cuerpo tiene que ser application/json"));
    }
    if let Some(v) = &head.version
        && !protocol::VERSIONS.contains(&v.as_str())
    {
        return Err(Answer::error(400, &format!("Versión del protocolo no admitida. Valen: {}", protocol::VERSIONS.join(", "))));
    }
    match head.length {
        None => Err(Answer::error(411, "Hace falta Content-Length")),
        Some(n) if n > MAX_BODY => Err(Answer::error(413, "El cuerpo pasa de 64 KB")),
        Some(n) => Ok(n),
    }
}

/// Lee algo más. `false`: han colgado.
fn more(stream: &mut TcpStream, buf: &mut Vec<u8>, until: Instant) -> Result<bool, Answer> {
    let late = || Answer::error(408, "La petición tarda demasiado en llegar");
    let left = until.saturating_duration_since(Instant::now());
    if left.is_zero() {
        return Err(late());
    }
    let _ = stream.set_read_timeout(Some(left));
    let mut part = [0; 4096];
    match stream.read(&mut part) {
        Ok(n) => {
            buf.extend_from_slice(&part[..n]);
            Ok(n > 0)
        }
        Err(e) if e.kind() == ErrorKind::Interrupted => Ok(true),
        Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => Err(late()),
        Err(_) => Ok(false),
    }
}

/// Una petición entera. `None`: han colgado antes de acabar.
fn attend(stream: &mut TcpStream, shared: &Shared) -> Option<Answer> {
    let until = Instant::now() + READ_FOR;
    let mut buf = Vec::new();
    let (head, used) = loop {
        match read_head(&buf) {
            Ok(Some(done)) => break done,
            Ok(None) if buf.len() > MAX_HEAD => return Some(Answer::error(431, "La cabecera es demasiado larga")),
            Ok(None) => {}
            Err(answer) => return Some(answer),
        }
        match more(stream, &mut buf, until) {
            Ok(true) => {}
            Ok(false) => return None,
            Err(answer) => return Some(answer),
        }
    };
    let access = *shared.access.read().unwrap_or_else(PoisonError::into_inner);
    let length = match check(&head, shared.port, &access) {
        Ok(n) => n,
        Err(answer) => {
            info!("mcp: petición rechazada ({})", answer.status);
            return Some(answer);
        }
    };
    if !shared.pace.lock().unwrap_or_else(PoisonError::into_inner).take(Instant::now()) {
        return Some(Answer::error(429, "Demasiadas peticiones seguidas").with("Retry-After: 1\r\n"));
    }
    if head.expects && stream.write_all(b"HTTP/1.1 100 Continue\r\n\r\n").is_err() {
        return None;
    }
    let mut body = buf.split_off(used);
    while body.len() < length {
        match more(stream, &mut body, until) {
            Ok(true) => {}
            Ok(false) => return None,
            Err(answer) => return Some(answer),
        }
    }
    body.truncate(length);
    if shared.stop.load(Ordering::Acquire) {
        return Some(Answer::error(503, "El servidor se está cerrando"));
    }
    Some(match protocol::answer(&body, access.level, |tool, args| shared.desk.ask(tool, args)) {
        Reply::Answer(v) => Answer::new(200, Some(v)),
        Reply::Accepted => Answer::new(202, None),
        Reply::Refused(v) => Answer::new(400, Some(v)),
    })
}

/// La dirección que se enseña y se da al agente.
pub fn address(port: u16) -> String {
    format!("http://127.0.0.1:{port}{PATH}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcp::commands::{queue, serve, Inbox, Waiting};
    use bevy::prelude::*;
    use serde_json::json;

    fn ping() -> Value {
        json!({ "jsonrpc": "2.0", "id": 1, "method": "ping" })
    }

    fn access(level: McpLevel) -> Access {
        Access { token: McpToken::from_hex(&"ab".repeat(32)).unwrap(), level }
    }

    fn server(level: McpLevel) -> (Server, Inbox) {
        let (desk, inbox) = queue();
        (Server::start(0, access(level), desk).unwrap(), inbox)
    }

    /// Manda `raw` tal cual y devuelve el número y la respuesta entera.
    fn raw(port: u16, raw: &[u8]) -> (u16, String) {
        let mut s = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        s.write_all(raw).unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).unwrap();
        let status = out.split(' ').nth(1).and_then(|n| n.parse().ok()).unwrap_or_else(|| panic!("sin respuesta: {out:?}"));
        (status, out)
    }

    /// Petición con las cabeceras de siempre, menos las que se cambien (`""` la quita).
    fn send(port: u16, method: &str, path: &str, changes: &[(&str, &str)], body: &str) -> (u16, String) {
        let (host, length, bearer) = (format!("127.0.0.1:{port}"), body.len().to_string(), format!("Bearer {}", "ab".repeat(32)));
        let mut headers = vec![("Host", host.as_str()), ("Content-Type", "application/json"), ("Accept", "application/json, text/event-stream"), ("Authorization", bearer.as_str()), ("Content-Length", length.as_str())];
        for c in changes {
            headers.retain(|h| h.0 != c.0);
            headers.push(*c);
        }
        let head: String = headers.iter().filter(|h| !h.1.is_empty()).map(|(k, v)| format!("{k}: {v}\r\n")).collect();
        raw(port, format!("{method} {path} HTTP/1.1\r\n{head}\r\n{body}").as_bytes())
    }

    fn post(port: u16, message: &Value) -> (u16, String) {
        send(port, "POST", PATH, &[], &message.to_string())
    }

    fn json_of(answer: &str) -> Value {
        serde_json::from_str(answer.split_once("\r\n\r\n").unwrap().1).unwrap()
    }

    #[test]
    fn a_good_request_is_answered_and_a_notice_has_no_body() {
        let (s, _inbox) = server(McpLevel::Read);
        let (status, out) = post(s.port(), &ping());
        assert_eq!((status, json_of(&out)), (200, json!({ "jsonrpc": "2.0", "id": 1, "result": {} })));
        assert!(out.contains("Content-Type: application/json\r\n") && !out.to_lowercase().contains("access-control") && !out.to_lowercase().contains("mcp-session-id"));
        let (status, out) = post(s.port(), &json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
        assert!(status == 202 && out.ends_with("\r\n\r\n") && out.contains("Content-Length: 0"), "{out}");
        let (status, out) = send(s.port(), "POST", PATH, &[("Host", &format!("localhost:{}", s.port())), ("MCP-Protocol-Version", "2025-06-18")], &ping().to_string());
        assert_eq!(status, 200, "{out}");
    }

    #[test]
    fn nobody_gets_in_without_the_token() {
        let (s, _inbox) = server(McpLevel::Admin);
        let good = "ab".repeat(32);
        for bad in ["".to_owned(), "Bearer".into(), "Bearer ".into(), format!("Bearer {}", "ac".repeat(32)), format!("Bearer {}", &good[..63]), format!("Bearer {good}a"), format!("Basic {good}"), good.clone()] {
            let (status, out) = send(s.port(), "POST", PATH, &[("Authorization", &bad)], &ping().to_string());
            assert!(status == 401 && out.contains("WWW-Authenticate: Bearer"), "{bad:?}: {out}");
            assert!(!out.contains(&good) && !out.contains("acac"), "el token no sale en la respuesta");
        }
        // Tampoco en la dirección.
        assert_eq!(send(s.port(), "POST", &format!("/mcp?token={good}"), &[("Authorization", "")], "{}").0, 404);
        // Uno nuevo vale al momento y el de antes deja de valer.
        s.allow(Access { token: McpToken::from_hex(&"cd".repeat(32)).unwrap(), level: McpLevel::Read });
        assert_eq!(post(s.port(), &ping()).0, 401);
        assert_eq!(send(s.port(), "POST", PATH, &[("Authorization", &format!("bearer {}", "CD".repeat(32)))], &ping().to_string()).0, 200);
    }

    #[test]
    fn each_wrong_request_has_its_number() {
        let (s, _inbox) = server(McpLevel::Read);
        let (p, ping) = (s.port(), ping().to_string());
        let with = |changes: &[(&str, &str)]| send(p, "POST", PATH, changes, &ping).0;
        for host in ["", "ejemplo.com", "127.0.0.1", "127.0.0.1:1", "ejemplo.com:38473", "127.0.0.1.ejemplo.com:38473", "0.0.0.0:38473"] {
            assert_eq!(with(&[("Host", host)]), 403, "{host}");
        }
        assert_eq!(with(&[("Origin", "https://ejemplo.com")]), 403);
        assert_eq!(with(&[("Origin", "null")]), 403);
        assert_eq!(with(&[("Origin", &format!("http://localhost:{p}"))]), 200);
        assert_eq!(send(p, "POST", "/", &[], &ping).0, 404);
        assert_eq!(send(p, "GET", "/.well-known/oauth-protected-resource", &[("Authorization", "")], "").0, 404);
        for method in ["GET", "DELETE", "PUT", "OPTIONS"] {
            let (status, out) = send(p, method, PATH, &[], "");
            assert!(status == 405 && out.contains("Allow: POST"), "{method}: {out}");
        }
        assert_eq!(with(&[("Content-Type", "text/plain")]), 415);
        assert_eq!(with(&[("Content-Length", "")]), 411);
        assert_eq!(with(&[("Content-Length", ""), ("Transfer-Encoding", "chunked")]), 411);
        assert_eq!(with(&[("Content-Length", "-4")]), 400);
        // Un agente de la norma nueva prueba así y luego saluda como los de antes.
        let (status, out) = send(p, "POST", PATH, &[("MCP-Protocol-Version", "2026-07-28")], &ping);
        assert!(status == 400 && json_of(&out)["error"]["message"].as_str().unwrap().contains("2025-11-25"), "{out}");
        assert_eq!(send(p, "POST", PATH, &[], "{no").0, 400);
        assert_eq!(raw(p, b"hola\r\n\r\n").0, 400);
    }

    #[test]
    fn what_is_too_big_is_refused_before_it_is_read() {
        let (s, _inbox) = server(McpLevel::Read);
        let long = |n: usize| format!("{{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\"{}}}", " ".repeat(n - 40));
        assert_eq!(long(MAX_BODY).len(), MAX_BODY);
        assert_eq!(send(s.port(), "POST", PATH, &[], &long(MAX_BODY)).0, 200);
        assert_eq!(send(s.port(), "POST", PATH, &[], &long(MAX_BODY + 1)).0, 413);
        assert_eq!(send(s.port(), "POST", PATH, &[("Content-Length", "99999999999")], "").0, 413);
        assert_eq!(send(s.port(), "POST", PATH, &[("X-Relleno", &"a".repeat(MAX_HEAD * 2))], "").0, 431);
        let many: String = (0..MAX_HEADERS + 1).map(|i| format!("X-{i}: 1\r\n")).collect();
        assert_eq!(raw(s.port(), format!("POST /mcp HTTP/1.1\r\n{many}\r\n").as_bytes()).0, 431);
    }

    #[test]
    fn a_body_in_pieces_and_a_polite_client_are_understood() {
        let (s, _inbox) = server(McpLevel::Read);
        let body = ping().to_string();
        let mut c = TcpStream::connect((Ipv4Addr::LOCALHOST, s.port())).unwrap();
        c.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        c.write_all(format!("POST /mcp HTTP/1.1\r\nHost: localhost:{}\r\nAuthorization: Bearer {}\r\nContent-Type: application/json; charset=utf-8\r\nExpect: 100-continue\r\nContent-Length: {}\r\n\r\n", s.port(), "ab".repeat(32), body.len()).as_bytes()).unwrap();
        let mut go = [0; 25];
        c.read_exact(&mut go).unwrap();
        assert_eq!(&go, b"HTTP/1.1 100 Continue\r\n\r\n");
        for part in body.as_bytes().chunks(7) {
            c.write_all(part).unwrap();
            std::thread::sleep(Duration::from_millis(5));
        }
        let mut out = String::new();
        c.read_to_string(&mut out).unwrap();
        assert!(out.starts_with("HTTP/1.1 200"), "{out}");
    }

    #[test]
    fn going_too_fast_is_slowed_down() {
        let start = Instant::now();
        let mut pace = Pace::new(start);
        assert_eq!((0..100).filter(|_| pace.take(start)).count(), PER_SECOND as usize);
        assert!(!pace.take(start + Duration::from_millis(10)));
        assert!(pace.take(start + Duration::from_millis(70)));
        assert_eq!((0..100).filter(|_| pace.take(start + Duration::from_secs(60))).count(), PER_SECOND as usize);
        let (s, _inbox) = server(McpLevel::Read);
        let all: Vec<u16> = (0..40).map(|_| post(s.port(), &ping()).0).collect();
        assert!(all[..15].iter().all(|x| *x == 200) && all.contains(&429), "{all:?}");
    }

    #[test]
    fn someone_who_never_finishes_does_not_block_the_rest() {
        let (s, _inbox) = server(McpLevel::Read);
        let stuck: Vec<_> = (0..MAX_CONNECTIONS - 1).map(|_| { let mut c = TcpStream::connect((Ipv4Addr::LOCALHOST, s.port())).unwrap(); c.write_all(b"POST /mcp HTTP/1.1\r\n").unwrap(); c }).collect();
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(post(s.port(), &ping()).0, 200);
        let _last = TcpStream::connect((Ipv4Addr::LOCALHOST, s.port())).unwrap();
        std::thread::sleep(Duration::from_millis(100));
        // Llena del todo, se dice; al irse alguien, vuelve a haber sitio.
        let mut c = TcpStream::connect((Ipv4Addr::LOCALHOST, s.port())).unwrap();
        let mut out = String::new();
        let _ = c.read_to_string(&mut out);
        assert!(out.starts_with("HTTP/1.1 503"), "{out}");
        drop(stuck);
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(post(s.port(), &ping()).0, 200);
    }

    #[test]
    fn closing_frees_the_port_and_a_busy_one_is_an_error() {
        let (first, _inbox) = server(McpLevel::Read);
        let port = first.port();
        let (desk, _other) = queue();
        let busy = Server::start(port, access(McpLevel::Read), desk.clone()).map(|_| ()).unwrap_err();
        assert_eq!(busy.kind(), ErrorKind::AddrInUse);
        assert_eq!(post(port, &ping()).0, 200);
        drop(first);
        assert!(TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, port).into(), Duration::from_millis(500)).is_err());
        let again = Server::start(port, access(McpLevel::Read), desk).unwrap();
        assert_eq!((again.port(), post(port, &ping()).0), (port, 200));
    }

    #[test]
    fn several_agents_at_once_reach_the_game() {
        let (s, inbox) = server(McpLevel::Read);
        let port = s.port();
        let mut app = App::new();
        app.insert_resource(inbox).init_resource::<Waiting>().add_systems(First, serve);
        let agents: Vec<_> = (0..6).map(|i| std::thread::spawn(move || post(port, &json!({ "jsonrpc": "2.0", "id": i, "method": "tools/call", "params": { "name": "get_capabilities" } })))).collect();
        while agents.iter().any(|a| !a.is_finished()) {
            app.update();
            std::thread::sleep(Duration::from_millis(1));
        }
        for (i, a) in agents.into_iter().enumerate() {
            let (status, out) = a.join().unwrap();
            let v = json_of(&out);
            assert_eq!((status, &v["id"], &v["result"]["isError"]), (200, &json!(i), &json!(false)), "{out}");
        }
    }
}
