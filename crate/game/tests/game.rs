//! The game steps without a window and with no GPU: the square's image loads
//! from the asset folder, the square turns by the time stepped, and the game
//! logs no warning or error.

use {
    bevy::{
        app::App,
        asset::AssetServer,
        log::{
            BoxedLayer, Level, LogPlugin,
            tracing::{
                Event, Subscriber,
                field::{Field, Visit},
            },
            tracing_subscriber::{Layer, layer::Context},
        },
        prelude::{Resource, Sprite, Transform, With, default},
        time::TimeUpdateStrategy,
    },
    game::{
        IMAGE, Spin, TURNS_PER_SECOND,
        headless::{Draw, app_from, plugins},
    },
    std::{
        f32::consts::TAU,
        fmt::Debug,
        sync::{Arc, Mutex, PoisonError},
        time::{Duration, Instant},
    },
};

/// The game time each update adds: a sixtieth of a second.
const STEP: Duration = Duration::from_micros(16_667);

/// Updates in the second the test steps.
const UPDATES: u16 = 60;

/// Longest the image may take to load, in wall time: the loader works on
/// other threads.
const LOAD_DEADLINE: Duration = Duration::from_secs(30);

/// Each warning and error the game logs, as `LEVEL target: fields`.
#[derive(Clone, Default, Resource)]
struct Faults(Arc<Mutex<Vec<String>>>);

/// Writes an event's fields onto a line.
struct Fields<'line>(&'line mut String);

impl Faults {
    /// The lines logged so far.
    fn lines(&self) -> Vec<String> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl<S: Subscriber> Layer<S> for Faults {
    fn on_event(&self, event: &Event<'_>, _: Context<'_, S>) {
        let metadata = event.metadata();

        // More verbose levels are greater: WARN and ERROR are the least.
        if *metadata.level() <= Level::WARN {
            let mut line = format!("{} {}:", metadata.level(), metadata.target());

            event.record(&mut Fields(&mut line));
            self.0
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(line);
        }
    }
}

impl Visit for Fields<'_> {
    fn record_debug(&mut self, field: &Field, value: &dyn Debug) {
        let text = if field.name() == "message" {
            format!("{value:?}")
        }
        else {
            format!("{}={value:?}", field.name())
        };

        self.0.push(' ');
        self.0.push_str(&text);
    }
}

/// Record the game's warnings and errors in a [`Faults`] resource.
#[expect(
    clippy::unnecessary_wraps,
    reason = "LogPlugin::custom_layer takes a function that may add no layer"
)]
fn record_faults(app: &mut App) -> Option<BoxedLayer> {
    let faults = Faults::default();

    app.insert_resource(faults.clone());

    Some(Box::new(faults))
}

/// The square's transform, `None` unless the game has one square.
fn square(app: &mut App) -> Option<Transform> {
    app.world_mut()
        .query_filtered::<&Transform, With<Spin>>()
        .single(app.world())
        .ok()
        .copied()
}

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

#[test]
fn the_square_shows_its_image_and_turns_by_the_time_stepped_with_nothing_logged_amiss() {
    let mut app = app_from(plugins(Draw::Nothing).set(LogPlugin {
        custom_layer: record_faults,
        ..default()
    }))
    .expect("the game is ready");
    let started = Instant::now();

    app.insert_resource(TimeUpdateStrategy::ManualDuration(STEP));
    app.update();

    while !image_loaded(&mut app) {
        assert!(
            started.elapsed() < LOAD_DEADLINE,
            "{IMAGE} did not load from the asset folder"
        );
        app.update();
    }

    let before = square(&mut app).expect("the game has one square").rotation;

    for _ in 0..UPDATES {
        app.update();
    }

    let after = square(&mut app).expect("the game has one square").rotation;
    let turned = before.angle_between(after);
    let expected = TURNS_PER_SECOND * TAU * STEP.as_secs_f32() * f32::from(UPDATES);

    assert!(
        (turned - expected).abs() < 1e-3,
        "the square turned {turned} radians in a second, not {expected}"
    );

    let faults = app.world().resource::<Faults>().lines();

    assert!(
        faults.is_empty(),
        "the game logged warnings or errors:\n{}",
        faults.join("\n")
    );
}
