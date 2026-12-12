//! The windowed platform: Bevy's default plugins with the game's window and
//! asset folder, and a warning when the renderer runs on the CPU.

use {
    crate::NAME,
    bevy::{
        app::{App, Plugin, PluginGroup, Startup},
        asset::{AssetMetaCheck, AssetPlugin},
        prelude::{DefaultPlugins, Res, Window, WindowPlugin, default},
        render::renderer::RenderAdapterInfo,
    },
    pure::fault::{Fault, warn},
    std::{
        env::current_exe,
        path::{Path, PathBuf},
    },
};

/// The game's platform in a window: on the desktop, or in the page's canvas.
pub struct Windowed;

impl Plugin for Windowed {
    fn build(&self, app: &mut App) {
        // np:mutant replace <impl Plugin for Windowed>::build with () // the platform needs a window: the decisions it calls are tested
        app.add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(window()),
                    ..default()
                })
                .set(asset_plugin()),
        )
        .add_systems(Startup, warn_on_cpu);
    }
}

/// The primary window, titled and named [`NAME`].
///
/// The name is its X11 class and Wayland app id, which the Linux launcher
/// finds it by. In the browser it draws into the page's `#bevy` canvas and
/// fits it.
#[must_use]
pub fn window() -> Window {
    Window {
        title: NAME.to_owned(),
        name: Some(NAME.to_owned()),
        canvas: Some("#bevy".to_owned()),
        fit_canvas_to_parent: true,
        prevent_default_event_handling: true,
        ..default()
    }
}

/// The asset folder for an executable in `exe_dir`, relative to that folder:
///
/// - in a macOS bundle (`<Title>.app/Contents/MacOS`), `../Resources/assets`;
/// - in an install prefix's `bin`, `../share/<name>/assets`;
/// - anywhere else, `assets`, Bevy's default, which `cargo run` and
///   `cargo test` resolve under the crate's folder and the browser under the
///   page.
#[must_use]
pub fn asset_root(exe_dir: &Path) -> PathBuf {
    if exe_dir.ends_with("Contents/MacOS") {
        PathBuf::from("../Resources/assets")
    }
    else if exe_dir.file_name().is_some_and(|name| name == "bin") {
        Path::new("../share").join(NAME).join("assets")
    }
    else {
        PathBuf::from("assets")
    }
}

/// The asset settings: the folder [`asset_root`] gives, and no `.meta` files.
///
/// The folder is the one for this executable, `assets` when its folder is
/// unknown, as in the browser. A static host serves no `.meta` files.
#[must_use]
pub fn asset_plugin() -> AssetPlugin {
    let exe_dir = current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
        .unwrap_or_default();

    AssetPlugin {
        file_path: asset_root(&exe_dir).to_string_lossy().into_owned(),
        meta_check: AssetMetaCheck::Never,
        ..default()
    }
}

/// The warning for a renderer that runs on the CPU, which draws slowly.
///
/// `adapter` is the adapter's name and `device` its device type, as wgpu's
/// `DeviceType` names its variant (Bevy does not re-export the type). It is
/// `Some` exactly for `Cpu`, a software driver.
#[must_use]
pub fn cpu_rendering(adapter: &str, device: &str) -> Option<Fault> {
    (device == "Cpu").then(|| Fault {
        what: format!("rendering on the CPU ({adapter})"),
        why: "no hardware driver was loaded".to_owned(),
        next: Some("see the README's hosts table".to_owned()),
    })
}

/// Warn when the renderer's adapter is a CPU.
fn warn_on_cpu(adapter: Option<Res<RenderAdapterInfo>>) {
    // np:mutant replace warn_on_cpu with () // only a renderer on a CPU calls it: cpu_rendering is tested
    if let Some(fault) =
        adapter.and_then(|info| cpu_rendering(&info.name, &format!("{:?}", info.device_type)))
    {
        warn(&fault, &[]);
    }
}

#[cfg(test)]
mod tests {
    use {
        crate::{
            NAME,
            window::{asset_plugin, asset_root, cpu_rendering, window},
        },
        bevy::asset::AssetMetaCheck,
        std::{
            env::current_exe,
            path::{Path, PathBuf},
        },
    };

    #[test]
    fn find_assets_from_the_executables_folder() {
        assert_eq!(
            asset_root(Path::new("/Applications/game.app/Contents/MacOS")),
            PathBuf::from("../Resources/assets"),
            "a macOS bundle keeps its assets in Contents/Resources"
        );
        assert_eq!(
            asset_root(Path::new("/home/player/.local/bin")),
            Path::new("../share").join(NAME).join("assets"),
            "an install prefix keeps its assets in share/<name>"
        );
        assert_eq!(
            asset_root(Path::new("/work/MacOS")),
            PathBuf::from("assets"),
            "a folder named MacOS outside a bundle is not a bundle"
        );
        assert_eq!(
            asset_root(Path::new("/work/target/bevy-dev")),
            PathBuf::from("assets"),
            "anywhere else the assets are Bevy's default folder"
        );
    }

    #[test]
    fn the_asset_settings_follow_the_executable_and_read_no_meta_files() {
        let settings = asset_plugin();
        let exe = current_exe().expect("the test knows its executable");
        let exe_dir = exe.parent().expect("the executable is in a folder");

        assert_eq!(
            settings.file_path,
            asset_root(exe_dir).to_string_lossy(),
            "the asset folder is the executable's"
        );
        assert!(
            matches!(settings.meta_check, AssetMetaCheck::Never),
            "a static host serves no .meta files"
        );
    }

    #[test]
    fn the_window_is_found_by_the_crate_name() {
        let window = window();

        assert_eq!(
            (window.title.as_str(), window.name.as_deref()),
            ("game", Some("game")),
            "the launcher finds the window by the crate's name"
        );
    }

    #[test]
    fn only_a_cpu_adapter_is_warned_about() {
        let fault = cpu_rendering("llvmpipe", "Cpu").expect("a CPU adapter is warned about");

        assert_eq!(
            fault.what, "rendering on the CPU (llvmpipe)",
            "the warning names the adapter"
        );
        assert!(
            cpu_rendering("Apple M2", "IntegratedGpu").is_none(),
            "an integrated GPU is not warned about"
        );
        assert!(
            cpu_rendering("Radeon", "DiscreteGpu").is_none(),
            "a discrete GPU is not warned about"
        );
    }
}
