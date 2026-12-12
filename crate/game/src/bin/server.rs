//! The game `game` without a window, serving the Bevy Remote Protocol over
//! HTTP on `127.0.0.1:15702`, Bevy's default port. A second server's port is
//! `RemoteHttpPlugin::default().with_port(…)` here. Ctrl-C stops it.

use {
    bevy::{
        app::{App, AppExit, ScheduleRunnerPlugin},
        remote::{RemotePlugin, http::RemoteHttpPlugin},
    },
    game::{
        GamePlugin,
        headless::{Draw, plugins},
    },
    std::time::Duration,
};

/// The time between two updates: 60 a second.
const UPDATE_EVERY: Duration = Duration::from_micros(16_667);

fn main() -> AppExit {
    // np:mutant replace main -> AppExit with Default::default() // serving needs a running process: the headless tests run GamePlugin
    App::new()
        .add_plugins((
            plugins(Draw::Nothing),
            GamePlugin,
            ScheduleRunnerPlugin::run_loop(UPDATE_EVERY),
            RemotePlugin::default(),
            RemoteHttpPlugin::default(),
        ))
        .run()
}
