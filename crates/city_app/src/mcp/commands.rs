//! De la red al juego: las llamadas esperan en una cola corta y el juego las atiende en su hilo, en
//! orden, una vez por fotograma. Quien llama espera su respuesta un rato y, si no llega, se va.
//!
//! Una llamada abandonada antes de empezar no se hace nunca: lo dice [`Ticket`], que solo deja pasar a
//! uno de los dos. Así un «no ha contestado a tiempo» no esconde un cambio que llega después.

use super::schema::Args;
use super::tools::Tool;
use bevy::prelude::*;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, RecvTimeoutError, SyncSender, TrySendError};
use std::sync::{Arc, Mutex, PoisonError};

/// Llamadas que caben en la cola y las que se atienden en un fotograma.
const QUEUE: usize = 32;
const PER_FRAME: usize = 16;

/// Por qué no se ha hecho lo que se pedía. Los nombres son parte del contrato con el agente.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Code {
    NoGame,
    Paused,
    InvalidParams,
    OutOfBounds,
    NotLoaded,
    NotFound,
    Permission,
    Conflict,
    Unsupported,
    Timeout,
    Internal,
}

impl Code {
    pub fn key(self) -> &'static str {
        match self {
            Self::NoGame => "E_NO_GAME",
            Self::Paused => "E_PAUSED",
            Self::InvalidParams => "E_INVALID_PARAMS",
            Self::OutOfBounds => "E_OUT_OF_BOUNDS",
            Self::NotLoaded => "E_NOT_LOADED",
            Self::NotFound => "E_NOT_FOUND",
            Self::Permission => "E_PERMISSION",
            Self::Conflict => "E_CONFLICT",
            Self::Unsupported => "E_UNSUPPORTED",
            Self::Timeout => "E_TIMEOUT",
            Self::Internal => "E_INTERNAL",
        }
    }
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[error("{}: {message}", code.key())]
pub struct ToolError {
    pub code: Code,
    pub message: String,
    /// Algo más que ayude a seguir, sin rutas ni detalles internos.
    pub details: Option<Value>,
}

impl ToolError {
    pub fn new(code: Code, message: impl Into<String>) -> Self {
        Self { code, message: message.into(), details: None }
    }

    pub fn with(mut self, details: Value) -> Self {
        self.details = Some(details);
        self
    }

    pub fn to_json(&self) -> Value {
        let mut error = json!({ "code": self.code.key(), "message": self.message });
        if let Some(d) = &self.details {
            error["details"] = d.clone();
        }
        json!({ "ok": false, "error": error })
    }
}

/// Lo que devuelve una herramienta que ha ido bien.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Success {
    pub data: Value,
    pub message: String,
    /// Una imagen PNG, además del texto.
    pub png: Option<Vec<u8>>,
}

impl Success {
    pub fn new(data: Value, message: impl Into<String>) -> Self {
        Self { data, message: message.into(), png: None }
    }

    pub fn to_json(&self) -> Value {
        json!({ "ok": true, "data": self.data, "message": self.message })
    }
}

pub type Outcome = Result<Success, ToolError>;

/// Mira si ya se sabe cómo ha acabado algo que tarda más de un fotograma.
pub type Poll = Box<dyn FnMut(&mut World) -> Option<Outcome> + Send + Sync>;

/// Lo que contesta una herramienta al empezar.
pub enum Step {
    Done(Success),
    /// Aún no: se vuelve a mirar en cada fotograma.
    Wait(Poll),
}

impl From<Success> for Step {
    fn from(s: Success) -> Self {
        Self::Done(s)
    }
}

const QUEUED: u8 = 0;
const TAKEN: u8 = 1;
const GIVEN_UP: u8 = 2;

/// Quién se queda la llamada: el juego, al empezarla, o quien llamó, al cansarse.
#[derive(Debug, Clone, Default)]
struct Ticket(Arc<AtomicU8>);

impl Ticket {
    fn claim(&self, to: u8) -> bool {
        self.0.compare_exchange(QUEUED, to, Ordering::AcqRel, Ordering::Acquire).is_ok()
    }
}

struct Call {
    tool: &'static Tool,
    args: Args,
    ticket: Ticket,
    reply: SyncSender<Outcome>,
}

/// El lado de la red.
#[derive(Clone)]
pub struct Desk(SyncSender<Call>);

impl Desk {
    /// Pide algo al juego y espera la respuesta, como mucho lo que admite la herramienta.
    pub fn ask(&self, tool: &'static Tool, args: Args) -> Outcome {
        let (reply, answer) = sync_channel(1);
        let ticket = Ticket::default();
        match self.0.try_send(Call { tool, args, ticket: ticket.clone(), reply }) {
            Ok(()) => {}
            Err(TrySendError::Full(_)) => return Err(ToolError::new(Code::Timeout, "Hay demasiadas órdenes en espera: prueba dentro de un momento")),
            Err(TrySendError::Disconnected(_)) => return Err(closing()),
        }
        match answer.recv_timeout(tool.patience) {
            Ok(outcome) => outcome,
            Err(RecvTimeoutError::Disconnected) => Err(closing()),
            Err(RecvTimeoutError::Timeout) if ticket.claim(GIVEN_UP) => Err(ToolError::new(Code::Timeout, "El juego no ha contestado a tiempo; la orden no se ha hecho")),
            // Ya había empezado: puede llegar justo ahora.
            Err(RecvTimeoutError::Timeout) => answer.try_recv().unwrap_or_else(|_| Err(unfinished())),
        }
    }
}

fn unfinished() -> ToolError {
    ToolError::new(Code::Timeout, "La orden ha empezado, pero no ha acabado a tiempo: mira el estado antes de repetirla")
}

fn closing() -> ToolError {
    ToolError::new(Code::Internal, "El juego se está cerrando")
}

/// El lado del juego.
#[derive(Resource)]
pub struct Inbox(Mutex<Receiver<Call>>);

/// Lo que se ha empezado y aún no ha acabado.
#[derive(Resource, Default)]
pub struct Waiting(Vec<(Poll, SyncSender<Outcome>, std::time::Instant)>);

pub fn queue() -> (Desk, Inbox) {
    let (send, receive) = sync_channel(QUEUE);
    (Desk(send), Inbox(Mutex::new(receive)))
}

/// Atiende lo que ha llegado. Va también en pausa: es cada herramienta la que dice si puede.
pub fn serve(world: &mut World) {
    let mut waiting = std::mem::take(&mut world.resource_mut::<Waiting>().0);
    waiting.retain_mut(|(poll, reply, until)| match poll(world) {
        Some(outcome) => {
            // Si ya no hay nadie esperando, da igual.
            let _ = reply.try_send(outcome);
            false
        }
        None if std::time::Instant::now() < *until => true,
        // El reloj de quien espera puede ir por detrás: si solo se soltara, parecería que el juego se cierra.
        None => {
            let _ = reply.try_send(Err(unfinished()));
            false
        }
    });
    let calls: Vec<Call> = {
        let inbox = world.resource::<Inbox>();
        let receiver = inbox.0.lock().unwrap_or_else(PoisonError::into_inner);
        receiver.try_iter().take(PER_FRAME).collect()
    };
    for call in calls.into_iter().filter(|c| c.ticket.claim(TAKEN)) {
        match call.tool.start(world, &call.args) {
            Ok(Step::Done(s)) => {
                let _ = call.reply.try_send(Ok(s));
            }
            Ok(Step::Wait(poll)) => waiting.push((poll, call.reply, std::time::Instant::now() + call.tool.patience)),
            Err(e) => {
                let _ = call.reply.try_send(Err(e));
            }
        }
    }
    world.resource_mut::<Waiting>().0 = waiting;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcp::schema::{Kind, Param};
    use crate::mcp::tools::{Effect, Run, When};
    use gameplay::settings::McpLevel;
    use std::time::Duration;

    #[derive(Resource, Default)]
    struct Count(i64);

    fn add(world: &mut World, args: &Args) -> Result<Step, ToolError> {
        let mut count = world.resource_mut::<Count>();
        count.0 = count.0 * 10 + args.integer("n").unwrap_or(0);
        Ok(Success::new(json!(count.0), "sumado").into())
    }

    fn slow(_: &mut World, _: &Args) -> Result<Step, ToolError> {
        let mut frames = 0;
        Ok(Step::Wait(Box::new(move |_| {
            frames += 1;
            (frames == 3).then(|| Ok(Success::new(json!(frames), "por fin")))
        })))
    }

    fn never(_: &mut World, _: &Args) -> Result<Step, ToolError> {
        Ok(Step::Wait(Box::new(|_| None)))
    }

    const PARAMS: &[Param] = &[Param::optional("n", Kind::Integer { min: 0, max: 9 }, "")];

    const fn tool(run: Run, ms: u64) -> Tool {
        Tool { name: "prueba", about: "", level: McpLevel::Read, effect: Effect::Read, when: When::Always, patience: Duration::from_millis(ms), params: PARAMS, run }
    }
    static ADD: Tool = tool(add, 2000);
    static SLOW: Tool = tool(slow, 2000);
    static NEVER: Tool = tool(never, 60);
    static HURRIED: Tool = tool(add, 30);

    fn n(n: i64) -> Args {
        Args::check(ADD.params, json!({ "n": n })).unwrap()
    }

    fn game() -> (App, Desk) {
        let (desk, inbox) = queue();
        let mut app = App::new();
        app.insert_resource(inbox).init_resource::<Waiting>().init_resource::<Count>().add_systems(First, serve);
        (app, desk)
    }

    /// Fotogramas hasta que acabe quien pregunta.
    fn run<T: Send + 'static>(app: &mut App, ask: impl FnOnce() -> T + Send + 'static) -> T {
        let asking = std::thread::spawn(ask);
        while !asking.is_finished() {
            app.update();
            std::thread::sleep(Duration::from_millis(1));
        }
        asking.join().unwrap()
    }

    #[test]
    fn calls_are_done_in_order_and_answered() {
        let (mut app, desk) = game();
        let data = run(&mut app, move || (1..=4).map(|i| desk.ask(&ADD, n(i)).unwrap().data).collect::<Vec<_>>());
        assert_eq!(data, [json!(1), json!(12), json!(123), json!(1234)]);
    }

    #[test]
    fn something_slow_answers_when_it_is_ready_without_holding_the_rest() {
        let (mut app, desk) = game();
        let other = desk.clone();
        let (slow, quick) = run(&mut app, move || {
            let slow = std::thread::spawn(move || desk.ask(&SLOW, Args::default()));
            let quick = other.ask(&ADD, n(7));
            (slow.join().unwrap(), quick)
        });
        assert_eq!((slow.unwrap().data, quick.unwrap().data), (json!(3), json!(7)));
        assert!(app.world().resource::<Waiting>().0.is_empty());
    }

    #[test]
    fn a_call_nobody_waits_for_is_never_done() {
        let (mut app, desk) = game();
        // El juego está parado: nadie la atiende.
        let e = desk.ask(&HURRIED, n(5)).unwrap_err();
        assert_eq!(e.code, Code::Timeout);
        app.update();
        assert_eq!(app.world().resource::<Count>().0, 0);
    }

    #[test]
    fn something_that_never_ends_is_given_up_on_both_sides() {
        let (mut app, desk) = game();
        let e = run(&mut app, move || desk.ask(&NEVER, Args::default())).unwrap_err();
        assert_eq!(e.code, Code::Timeout);
        assert!(e.message.contains("ha empezado"), "{e}");
        std::thread::sleep(Duration::from_millis(80));
        app.update();
        assert!(app.world().resource::<Waiting>().0.is_empty());
    }

    #[test]
    fn a_full_queue_and_a_closed_game_answer_at_once() {
        let (desk, _inbox) = queue();
        for _ in 0..QUEUE {
            assert!(desk.0.try_send(Call { tool: &ADD, args: n(1), ticket: Ticket::default(), reply: sync_channel(1).0 }).is_ok());
        }
        let started = std::time::Instant::now();
        let full = desk.ask(&ADD, n(1)).unwrap_err();
        assert!(full.code == Code::Timeout && full.message.contains("demasiadas"), "{full}");
        // Y al cerrar el juego, quien esperaba y quien llega después.
        let (desk, inbox) = queue();
        let waiting = std::thread::spawn({ let desk = desk.clone(); move || desk.ask(&ADD, n(1)) });
        std::thread::sleep(Duration::from_millis(50));
        drop(inbox);
        assert_eq!(waiting.join().unwrap().unwrap_err().code, Code::Internal);
        assert_eq!(desk.ask(&ADD, n(1)).unwrap_err().code, Code::Internal);
        assert!(started.elapsed() < ADD.patience, "se dice en el momento");
    }

    #[test]
    fn errors_say_their_code() {
        let e = ToolError::new(Code::NoGame, "No hay partida").with(json!({ "mode": "titulo" }));
        assert_eq!(e.to_json(), json!({ "ok": false, "error": { "code": "E_NO_GAME", "message": "No hay partida", "details": { "mode": "titulo" } } }));
        assert_eq!(Success::new(json!(1), "bien").to_json(), json!({ "ok": true, "data": 1, "message": "bien" }));
    }
}
