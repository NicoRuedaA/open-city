//! Lo que hace el protagonista: andar, agacharse, apuntar, disparar, pegar, conducir, caerse y volver a empezar.
//!
//! Lo usan el juego y `cargo gameplay` (gameplay/README.md). Aquí no hay calles, misiones ni policías: lo que
//! hace falta saber de una persona, de un coche o de la partida está en [`persons`], [`cars`] y [`game`], y lo
//! rellena quien usa el módulo.

// Los parámetros de un sistema de Bevy salen largos.
#![allow(clippy::type_complexity, clippy::too_many_arguments)]

pub mod blast;
pub mod boarding;
pub mod boost;
pub mod bullet_marks;
pub mod camera;
pub mod cars;
pub mod charred;
pub mod config;
pub mod crime;
pub mod crosshair;
pub mod dents;
pub mod driving;
pub mod feel;
pub mod figures;
pub mod fists;
pub mod game;
pub mod ground;
pub mod health;
pub mod moves;
pub mod people;
pub mod persons;
pub mod player;
pub mod ragdoll;
pub mod respawn;
pub mod scope;
pub mod seat;
pub mod settings;
pub mod shake;
pub mod sound;
pub mod weapon;
