//! ProceduraSuite editor entry point.
//!
//! First GUI slice: a 3D view of the generated hut with an orbit camera, a parameter panel, an outliner,
//! undo/redo and glTF export. The dockable editor shell and gizmos follow in M3.

#![warn(clippy::panic, clippy::expect_used)]
#![expect(clippy::needless_pass_by_value, reason = "Bevy system parameters are taken by value")]

mod editor;
mod logging;
mod orbit;
mod scene;
mod ui;

use bevy::log::LogPlugin;
use bevy::prelude::{App, ClearColor, Color, DefaultPlugins, PluginGroup, Startup, Update, Window, WindowPlugin};
use bevy_egui::{EguiPlugin, EguiPrimaryContextPass};
use color_eyre::eyre::{Result, WrapErr};

fn main() -> Result<()> {
    color_eyre::install()?;
    let _log_guard = logging::init();

    tracing::info!("starting ProceduraSuite");
    let editor = editor::Editor::new().wrap_err("cannot open the default building")?;
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "ProceduraSuite".into(),
                        ..Window::default()
                    }),
                    ..WindowPlugin::default()
                })
                .build()
                .disable::<LogPlugin>(),
        )
        .add_plugins(EguiPlugin::default())
        .insert_resource(ClearColor(Color::srgb(0.55, 0.68, 0.82)))
        .insert_resource(editor)
        .add_systems(Startup, scene::setup_scene)
        .add_systems(Update, (orbit::orbit_camera, scene::rebuild_scene))
        .add_systems(EguiPrimaryContextPass, ui::editor_ui)
        .run();
    Ok(())
}
