//! Lo que puede estropear la partida: el ritmo del reloj, explosiones y daño.

use super::super::commands::Success;
use super::*;
use crate::hud::PlayerHealth;
use crate::weapon::Explosion;
use gameplay::people::PlayerHurt;

const fn tool(name: &'static str, about: &'static str, effect: Effect, params: &'static [Param], run: Run) -> Tool {
    Tool { name, about, level: McpLevel::Admin, effect, when: When::Running, patience: QUICK, params, run }
}

pub(super) static TOOLS: &[Tool] = &[
    tool("set_time_scale", "Cambia el ritmo del juego: 1 es el normal. Dura hasta que se cambie, se use la cámara lenta del coche o se cierre el juego.", Effect::Set, &[Param::needed("scale", Kind::Number { min: 0.1, max: 4.0 }, "Veces el ritmo normal, de 0,1 a 4.")], set_time_scale),
    tool(
        "explode_at",
        "Provoca una explosión como la de un misil: rompe edificios, coches y mobiliario, hiere a la gente y cuenta como un delito de quien juega: viene la policía. De serie no deja hacerla donde alcance a quien juega.",
        Effect::Destroy,
        &[
            Param::needed("x", METERS, "Metros hacia el este."),
            Param::needed("z", METERS, "Metros hacia el sur."),
            Param::optional("y", METERS, "Altura (m). De serie, a un metro del suelo."),
            Param::optional("safe_player", Kind::Flag, "No hacerla si alcanza a quien juega. De serie, true."),
        ],
        explode_at,
    ),
    tool("damage_player", "Hace daño a quien juega: se gasta antes el chaleco. Si se queda sin vida, vuelve a empezar como al morir.", Effect::Destroy, &[Param::needed("amount", Kind::Number { min: 1.0, max: 200.0 }, "Puntos de daño.")], damage_player),
];

fn set_time_scale(world: &mut World, args: &Args) -> Result<Step, ToolError> {
    let scale = args.number("scale").unwrap_or(1.0);
    need::<Time<Virtual>>(world, "reloj")?.set_relative_speed(scale);
    Ok(Success::new(json!({ "scale": short(scale) }), format!("El juego va a {scale} veces su ritmo")).into())
}

/// Lo que alcanza a una persona, en radios de la explosión (`gameplay::health`).
const REACH: f32 = 1.7;

fn explode_at(world: &mut World, args: &Args) -> Result<Step, ToolError> {
    let mut pos = place(args)?;
    built(world, pos)?;
    if !args.has("y") {
        pos.y += 1.0;
    }
    // La misma que la del lanzamisiles.
    let blast = world.get_resource::<crate::config::DestructionConfig>().cloned().unwrap_or_default();
    let me = me(world)?;
    let (gap, reach) = (me.at.distance(pos), blast.blast_radius_m * REACH);
    if args.flag("safe_player").unwrap_or(true) && gap < reach {
        return Err(ToolError::new(Code::Conflict, format!("Alcanzaría a quien juega, que está a {gap:.1} m: hacen falta {reach:.1}, o safe_player en false")));
    }
    world.write_message(Explosion { pos, dir: Vec3::ZERO, radius_m: blast.blast_radius_m, damage: blast.blast_damage, force: blast.blast_force }).ok_or_else(|| missing("explosiones"))?;
    Ok(Success::new(json!({ "position": point(pos), "radius": short(blast.blast_radius_m), "player_at": short(gap) }), "Explosión").into())
}

fn damage_player(world: &mut World, args: &Args) -> Result<Step, ToolError> {
    let before = *need::<PlayerHealth>(world, "vida")?;
    world.write_message(PlayerHurt { damage: args.number("amount").unwrap_or_default(), cause: "agente", source: None }).ok_or_else(|| missing("vida"))?;
    let mut frames = 0;
    Ok(Step::Wait(Box::new(move |world| {
        frames += 1;
        let h = *world.get_resource::<PlayerHealth>()?;
        if frames < 2 {
            return None;
        }
        let died = h.hp > before.hp;
        Some(Ok(Success::new(json!({ "hp": short(h.hp), "armor": short(h.armor), "died": died }), if died { "Se ha quedado sin vida y vuelve a empezar" } else { "Le ha dolido" })))
    })))
}
