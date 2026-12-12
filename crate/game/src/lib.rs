//! The game `game`: a square that turns, with no platform of its own.
//!
//! [`GamePlugin`] is the game. The window adds it to the windowed platform
//! ([`window::Windowed`]); the tests and the server add it to the game without
//! a window (`headless`, with the `headless` feature).

#![expect(
    clippy::needless_pass_by_value,
    reason = "Bevy systems and observers take their parameters (Res, Single, On) by value"
)]

#[cfg(feature = "headless")]
pub mod headless;
pub mod window;

/// The browser's random source: both getrandom majors in Bevy's graph select
/// their wasm backend through a feature alone, so the web build names them
/// here to link them.
#[cfg(target_family = "wasm")]
mod web_random {
    use {getrandom_03 as _, getrandom_04 as _};
}

use {
    bevy::{
        app::{App, Plugin, Startup, Update},
        asset::AssetServer,
        math::Vec2,
        prelude::{Camera2d, Commands, Component, Query, Res, Sprite, Time, Transform, default},
    },
    std::f32::consts::TAU,
};

/// The crate's name: the window's title and `name`, and the folder under
/// `share/` an install prefix keeps the assets in.
pub const NAME: &str = env!("CARGO_PKG_NAME");

/// The image the game shows, under the asset folder.
pub const IMAGE: &str = "icon.png";

/// The side of the square, in pixels.
pub const SIDE: f32 = 256.0;

/// How fast the square turns.
pub const TURNS_PER_SECOND: f32 = 0.25;

/// Turns its entity about the z axis.
#[derive(Component)]
pub struct Spin {
    /// Whole turns a second.
    pub turns_per_second: f32,
}

/// The game: a camera and a square showing [`IMAGE`], which turns at
/// [`TURNS_PER_SECOND`].
pub struct GamePlugin;

impl Plugin for GamePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, start).add_systems(Update, spin);
    }
}

/// Spawn the camera and the square.
fn start(mut commands: Commands, assets: Res<AssetServer>) {
    commands.spawn(Camera2d);
    commands.spawn((
        Sprite {
            image: assets.load(IMAGE),
            custom_size: Some(Vec2::splat(SIDE)),
            ..default()
        },
        Spin {
            turns_per_second: TURNS_PER_SECOND,
        },
    ));
}

/// Turn each [`Spin`] by its rate over the time since the last update.
fn spin(time: Res<Time>, mut spinning: Query<(&Spin, &mut Transform)>) {
    for (spin, mut transform) in &mut spinning {
        transform.rotate_z(spin.turns_per_second * TAU * time.delta_secs());
    }
}
