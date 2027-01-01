//! Servidor MCP: deja que un agente de este mismo PC mire la partida y actúe en ella. Apagado de serie;
//! se enciende en Ajustes → Servidor MCP. Cómo se usa: `docs/MCP.md`.
//!
//! - [`server`]: HTTP en `127.0.0.1`, en sus hilos.
//! - [`protocol`]: los mensajes de MCP.
//! - [`commands`]: la cola entre esos hilos y el juego.
//! - [`tools`]: lo que se puede pedir, con sus parámetros ([`schema`]).

pub mod commands;
pub mod protocol;
pub mod schema;
pub mod server;
pub mod tools;

use crate::settings::Settings;
use bevy::prelude::*;
use commands::{queue, serve, Inbox, Waiting};
use gameplay::settings::McpToken;
use server::{address, Access, Server};
use std::io::ErrorKind;

/// Lo que se espera a que el puerto deje de cambiar en los ajustes antes de abrir el nuevo (s).
const SETTLE_S: f32 = 0.4;

/// Cómo está el servidor, para los ajustes.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    #[default]
    Off,
    On(u16),
    Failed(&'static str),
}

impl Status {
    /// En una palabra.
    pub fn word(self) -> &'static str {
        match self {
            Self::Off => "Apagado",
            Self::On(_) => "Activo",
            Self::Failed(_) => "Error",
        }
    }

    pub fn text(self) -> String {
        match self {
            Self::Off => "Apagado".into(),
            Self::On(port) => format!("Activo en {}", address(port)),
            Self::Failed(why) => format!("Error ({why})"),
        }
    }
}

/// El servidor abierto y el puerto con el que se ha intentado.
#[derive(Resource, Default)]
struct Own {
    server: Option<Server>,
    tried: Option<u16>,
    /// Puerto al que se está cambiando y lo que queda para abrirlo (s).
    next: Option<(u16, f32)>,
}

pub struct McpPlugin;

impl Plugin for McpPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Status>()
            .init_resource::<Own>()
            .init_resource::<Waiting>()
            // También en pausa: cada herramienta dice si puede.
            .add_systems(First, (manage, serve.run_if(resource_exists::<Inbox>)).chain())
            .add_systems(Last, close);
    }
}

/// Pone el servidor como digan los ajustes. Si no puede abrir el puerto lo dice y no insiste: se vuelve
/// a probar al apagarlo y encenderlo, o al cambiar de puerto.
fn manage(time: Res<Time<Real>>, mut settings: ResMut<Settings>, mut own: ResMut<Own>, mut status: ResMut<Status>, mut commands: Commands) {
    if !settings.mcp_active {
        if own.tried.is_some() {
            *own = Own::default();
            commands.remove_resource::<Inbox>();
            info!("mcp: apagado");
        }
        status.set_if_neq(Status::Off);
        return;
    }
    let Some(token) = settings.mcp_token else {
        match McpToken::random() {
            Some(t) => settings.mcp_token = Some(t),
            // Sin un token bueno no se abre nada.
            None => {
                status.set_if_neq(Status::Failed("no se ha podido crear el token"));
            }
        }
        return;
    };
    let (port, access) = (settings.mcp_port, Access { token, level: settings.mcp_level });
    if own.tried == Some(port) {
        own.next = None;
        if let Some(s) = &own.server {
            s.allow(access);
        }
        return;
    }
    if own.tried.is_some() {
        let left = match own.next {
            Some((p, left)) if p == port => left - time.delta_secs(),
            _ => SETTLE_S,
        };
        if left > 0.0 {
            own.next = Some((port, left));
            return;
        }
    }
    // Primero se cierra el de antes; quien esperase algo de él recibe que se está cerrando.
    *own = Own { tried: Some(port), ..default() };
    let (desk, inbox) = queue();
    commands.insert_resource(inbox);
    *status = match Server::start(port, access, desk) {
        Ok(s) => {
            let port = s.port();
            own.server = Some(s);
            info!("mcp: activo en {} (nivel {})", address(port), access.level.key());
            Status::On(port)
        }
        Err(e) => {
            warn!("mcp: no se ha podido abrir el puerto {port}: {}", e.kind());
            commands.remove_resource::<Inbox>();
            // Windows dice «sin permiso» de los puertos que se guarda para él.
            Status::Failed(if e.kind() == ErrorKind::AddrInUse { "puerto ocupado" } else { "no se puede usar ese puerto" })
        }
    };
}

/// Al salir se suelta el puerto antes de que arranque otra vez el juego con otra ciudad.
fn close(mut exit: MessageReader<AppExit>, mut own: ResMut<Own>) {
    if exit.read().count() > 0 {
        own.server = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::time::TimeUpdateStrategy;
    use std::net::{Ipv4Addr, TcpListener, TcpStream};
    use std::time::Duration;

    fn free_port() -> u16 {
        TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap().local_addr().unwrap().port()
    }

    fn is_open(port: u16) -> bool {
        TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, port).into(), Duration::from_millis(500)).is_ok()
    }

    fn app(port: u16) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, McpPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(100)))
            .insert_resource(Settings { mcp_port: port, ..default() });
        app.update();
        app
    }

    fn set(app: &mut App, change: impl FnOnce(&mut Settings)) {
        change(&mut app.world_mut().resource_mut::<Settings>());
        for _ in 0..8 {
            app.update();
        }
    }

    fn status(app: &App) -> Status {
        *app.world().resource::<Status>()
    }

    #[test]
    fn it_is_off_until_asked_and_makes_its_own_token() {
        let port = free_port();
        let mut app = app(port);
        assert_eq!((status(&app), is_open(port)), (Status::Off, false));
        assert_eq!(app.world().resource::<Settings>().mcp_token, None);
        set(&mut app, |s| s.mcp_active = true);
        assert_eq!((status(&app), is_open(port)), (Status::On(port), true));
        let token = app.world().resource::<Settings>().mcp_token;
        assert!(token.is_some());
        set(&mut app, |s| s.mcp_active = false);
        assert_eq!((status(&app), is_open(port)), (Status::Off, false));
        // Al volver a encenderlo es el mismo.
        set(&mut app, |s| s.mcp_active = true);
        assert!(is_open(port) && app.world().resource::<Settings>().mcp_token == token);
    }

    #[test]
    fn a_busy_port_is_told_and_the_game_goes_on() {
        let taken = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = taken.local_addr().unwrap().port();
        let mut app = app(port);
        set(&mut app, |s| s.mcp_active = true);
        assert_eq!(status(&app), Status::Failed("puerto ocupado"));
        assert_eq!(status(&app).text(), "Error (puerto ocupado)");
        drop(taken);
        set(&mut app, |s| s.mcp_active = false);
        set(&mut app, |s| s.mcp_active = true);
        assert_eq!(status(&app), Status::On(port));
    }

    #[test]
    fn changing_the_port_moves_the_server_once_it_settles() {
        let (from, to) = (free_port(), free_port());
        let mut app = app(from);
        set(&mut app, |s| s.mcp_active = true);
        app.world_mut().resource_mut::<Settings>().mcp_port = to;
        app.update();
        assert_eq!(status(&app), Status::On(from), "aún puede seguir cambiando");
        set(&mut app, |_| {});
        assert_eq!((status(&app), is_open(from), is_open(to)), (Status::On(to), false, true));
    }

    #[test]
    fn leaving_the_game_frees_the_port() {
        let port = free_port();
        let mut app = app(port);
        set(&mut app, |s| s.mcp_active = true);
        assert!(is_open(port));
        app.world_mut().write_message(AppExit::Success);
        app.update();
        assert!(!is_open(port));
    }

    #[test]
    fn the_settings_say_where_it_is() {
        assert_eq!(Status::Off.text(), "Apagado");
        assert_eq!(Status::On(38473).text(), "Activo en http://127.0.0.1:38473/mcp");
    }
}
