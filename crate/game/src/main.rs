//! The game `game` in a window.

// A release (no `dev` feature) opens no console window on Windows.
#![cfg_attr(not(feature = "dev"), windows_subsystem = "windows")]

use {
    bevy::app::{App, AppExit},
    game::{GamePlugin, window::Windowed},
};

fn main() -> AppExit {
    // np:mutant replace main -> AppExit with Default::default() // starting the game needs a window: the headless tests run GamePlugin
    App::new().add_plugins((Windowed, GamePlugin)).run()
}
