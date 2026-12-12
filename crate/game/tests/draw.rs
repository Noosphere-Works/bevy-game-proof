//! The game draws on the GPU: the square, offscreen, read back. It needs a
//! GPU adapter: Metal on macOS, or Mesa's lavapipe on Linux through the dev
//! shell's window run environment.

use {
    bevy::{
        app::App,
        asset::{AssetServer, Assets, Handle, RenderAssetUsages},
        camera::RenderTarget,
        color::{ColorToComponents as _, ColorToPacked as _},
        image::Image,
        prelude::{Add, Camera2d, ClearColor, Commands, On, ResMut, Resource, Sprite},
        render::{
            render_resource::TextureFormat,
            view::screenshot::{Screenshot, ScreenshotCaptured},
        },
    },
    game::headless::{Draw, app},
    std::time::{Duration, Instant},
};

/// The target's side, in pixels: the 256-pixel square at its centre leaves
/// its corners clear at any angle.
const SIZE: u32 = 512;

/// The target's centre, inside the square.
const CENTRE: u32 = 256;

/// The icon's slate, in sRGB bytes.
const SLATE: [u8; 3] = [91, 107, 127];

/// Updates after the image loads, so the square's pipeline is ready.
const WARM_UPDATES: u32 = 10;

/// Longest the image may take to load and the capture to arrive, in wall
/// time.
const DEADLINE: Duration = Duration::from_secs(30);

/// The capture, once it arrives.
#[derive(Default, Resource)]
struct Captured(Option<Image>);

/// Whether the square's image has loaded.
fn image_loaded(app: &mut App) -> bool {
    let image = app
        .world_mut()
        .query::<&Sprite>()
        .single(app.world())
        .map(|sprite| sprite.image.id())
        .ok();

    image.is_some_and(|image| {
        app.world()
            .resource::<AssetServer>()
            .is_loaded_with_dependencies(image)
    })
}

/// Make every camera the game spawns draw into a new `SIZE` x `SIZE` image.
fn draw_into_an_image(app: &mut App) -> Handle<Image> {
    let mut image = Image::new_target_texture(SIZE, SIZE, TextureFormat::Rgba8UnormSrgb, None);

    image.asset_usage = RenderAssetUsages::RENDER_WORLD;

    let target = app.world_mut().resource_mut::<Assets<Image>>().add(image);
    let render_target = RenderTarget::from(target.clone());

    app.add_observer(move |add: On<Add<Camera2d>>, mut commands: Commands| {
        commands.entity(add.entity).insert(render_target.clone());
    });

    target
}

/// Whether `color`, in sRGB from 0 to 1, is `bytes` give or take two steps.
fn near(color: [f32; 3], bytes: [u8; 3]) -> bool {
    color
        .iter()
        .zip(bytes)
        .all(|(channel, byte)| (channel - f32::from(byte) / 255.0).abs() < 2.0 / 255.0)
}

#[test]
fn the_square_is_drawn_over_the_clear_colour() {
    let mut app = app(Draw::Offscreen).expect("the game is ready on a GPU");
    let target = draw_into_an_image(&mut app);
    let started = Instant::now();

    app.init_resource::<Captured>();

    while !image_loaded(&mut app) {
        assert!(started.elapsed() < DEADLINE, "the image did not load");
        app.update();
    }

    for _ in 0..WARM_UPDATES {
        app.update();
    }

    app.world_mut().spawn(Screenshot::image(target)).observe(
        |captured: On<ScreenshotCaptured>, mut slot: ResMut<Captured>| {
            slot.0 = Some(captured.image.clone());
        },
    );

    while app.world().resource::<Captured>().0.is_none() {
        assert!(started.elapsed() < DEADLINE, "the capture did not arrive");
        app.update();
    }

    let image = app
        .world_mut()
        .resource_mut::<Captured>()
        .0
        .take()
        .expect("the capture arrived");
    let pixel = |x, y| {
        image
            .get_color_at(x, y)
            .expect("the pixel is in the image")
            .to_srgba()
            .to_f32_array_no_alpha()
    };
    let clear = app
        .world()
        .resource::<ClearColor>()
        .0
        .to_srgba()
        .to_u8_array_no_alpha();

    assert!(
        near(pixel(CENTRE, CENTRE), SLATE),
        "the centre is the icon's slate, not {:?}",
        pixel(CENTRE, CENTRE)
    );
    assert!(
        near(pixel(0, 0), clear),
        "the corner is the clear colour {clear:?}, not {:?}",
        pixel(0, 0)
    );
}
