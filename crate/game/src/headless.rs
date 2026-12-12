//! The game without a window, for the tests and the server (the `headless`
//! feature).
//!
//! [`app`] builds it from Bevy's default plugins without winit, audio or
//! gamepads, with no primary window and the windowed platform's asset
//! settings, and makes it ready for its first update, as `App::run` does
//! before its runner. With [`Draw::Nothing`] it has no renderer at all; with
//! [`Draw::Offscreen`] a camera can draw on the GPU into an image, which a
//! screenshot captures.

use {
    crate::{GamePlugin, window::asset_plugin},
    bevy::{
        app::{App, Plugin, PluginGroup, PluginGroupBuilder, PluginsState},
        asset::AssetApp,
        audio::AudioPlugin,
        core_pipeline::CorePipelinePlugin,
        gilrs::GilrsPlugin,
        gizmos_render::GizmoRenderPlugin,
        image::{CompressedImageFormats, ImageLoader},
        post_process::PostProcessPlugin,
        prelude::{DefaultPlugins, WindowPlugin, default},
        render::{RenderPlugin, pipelined_rendering::PipelinedRenderingPlugin},
        sprite_render::SpriteRenderPlugin,
        tasks::tick_global_task_pools_on_main_thread,
        ui_render::UiRenderPlugin,
        window::ExitCondition,
        winit::WinitPlugin,
    },
    std::{
        error::Error,
        fmt::{Display, Formatter, Result as FmtResult},
        time::{Duration, Instant},
    },
};

/// Longest [`app`] waits for the plugins to be ready. The GPU adapter takes
/// well under a second; one that has not arrived in this long never will.
pub const READY_DEADLINE: Duration = Duration::from_secs(30);

/// Whether the game without a window draws.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Draw {
    /// Nothing is drawn: the game has no renderer and uses no GPU.
    Nothing,
    /// A camera draws on the GPU into the image it targets. The render world
    /// runs inside each update and pipelines compile before it ends, so a
    /// capture shows the update that drew it.
    Offscreen,
}

/// The plugins were not ready within [`READY_DEADLINE`], such as a renderer
/// whose GPU adapter request never returns.
#[derive(Debug)]
pub struct NotReady;

/// Loads images for the game without a renderer.
///
/// Bevy's renderer registers the image loader, with the compressed formats
/// its GPU supports; without it, as its warning advises, the loader is
/// registered by hand, with none.
pub struct LoadImages;

impl Display for NotReady {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        write!(
            formatter,
            "the game's plugins were not ready within {} s",
            READY_DEADLINE.as_secs()
        )
    }
}

impl Error for NotReady {}

impl Plugin for LoadImages {
    fn build(&self, app: &mut App) {
        app.register_asset_loader(ImageLoader::new(CompressedImageFormats::NONE));
    }
}

/// Bevy's default plugins for the game without a window that draws as
/// `draw` says.
///
/// [`Draw::Nothing`] leaves out Bevy's renderer, `bevy_render` and the
/// plugins built on it, and keeps the plugins of the game's API (sprites,
/// cameras, UI, images and assets), which need no renderer; [`LoadImages`]
/// takes the renderer's one job the game still needs. A renderer with no GPU
/// backend would still add its extraction plugins, which log an error for the
/// render world they cannot find.
#[must_use]
pub fn plugins(draw: Draw) -> PluginGroupBuilder {
    let platform = DefaultPlugins
        .build()
        .disable::<WinitPlugin>()
        .disable::<AudioPlugin>()
        .disable::<GilrsPlugin>()
        .set(WindowPlugin {
            primary_window: None,
            exit_condition: ExitCondition::DontExit,
            close_when_requested: false,
            ..default()
        })
        .set(asset_plugin());

    match draw {
        Draw::Nothing => platform
            .disable::<RenderPlugin>()
            .disable::<PipelinedRenderingPlugin>()
            .disable::<CorePipelinePlugin>()
            .disable::<PostProcessPlugin>()
            .disable::<SpriteRenderPlugin>()
            .disable::<UiRenderPlugin>()
            .disable::<GizmoRenderPlugin>()
            .add(LoadImages),
        Draw::Offscreen => platform
            .set(RenderPlugin {
                synchronous_pipeline_compilation: true,
                ..default()
            })
            .disable::<PipelinedRenderingPlugin>(),
    }
}

/// The game without a window that draws as `draw` says, ready for its first
/// update.
///
/// # Errors
///
/// Returns [`NotReady`] when the plugins are not ready within
/// [`READY_DEADLINE`].
pub fn app(draw: Draw) -> Result<App, NotReady> {
    app_from(plugins(draw))
}

/// The game on `plugins`, such as [`plugins`] with one replaced, ready for
/// its first update.
///
/// # Errors
///
/// Returns [`NotReady`] when the plugins are not ready within
/// [`READY_DEADLINE`].
pub fn app_from(plugins: PluginGroupBuilder) -> Result<App, NotReady> {
    let mut app = App::new();
    let started = Instant::now();

    app.add_plugins((plugins, GamePlugin));

    while app.plugins_state() == PluginsState::Adding {
        // np:mutant replace > with == in app // only an adapter that never arrives reaches the deadline
        // np:mutant replace > with >= in app // only an adapter that never arrives reaches the deadline
        if started.elapsed() > READY_DEADLINE {
            return Err(NotReady);
        }

        tick_global_task_pools_on_main_thread();
    }

    app.finish();
    app.cleanup();

    Ok(app)
}

#[cfg(test)]
mod tests {
    use crate::headless::NotReady;

    #[test]
    fn not_ready_names_the_deadline() {
        assert_eq!(
            NotReady.to_string(),
            "the game's plugins were not ready within 30 s",
            "the refusal names how long it waited"
        );
    }
}
