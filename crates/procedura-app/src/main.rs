//! ProceduraSuite editor entry point.
//!
//! M0 skeleton: opens an empty window with a placeholder egui panel. The real editor shell arrives in M3.

#![warn(clippy::panic, clippy::expect_used)]

mod logging;

use bevy::ecs::error::Result as BevyResult;
use bevy::log::LogPlugin;
use bevy::prelude::{
    App, Camera2d, ClearColor, Color, Commands, DefaultPlugins, PluginGroup, Startup, Window, WindowPlugin,
};
use bevy_egui::{EguiContexts, EguiPlugin, EguiPrimaryContextPass, egui};
use color_eyre::eyre::Result;

fn main() -> Result<()> {
    color_eyre::install()?;
    let _log_guard = logging::init();

    tracing::info!("starting ProceduraSuite");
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
        .insert_resource(ClearColor(Color::srgb(0.08, 0.08, 0.09)))
        .add_systems(Startup, spawn_camera)
        .add_systems(EguiPrimaryContextPass, placeholder_ui)
        .run();
    Ok(())
}

/// Spawns the 2D camera that egui renders through.
fn spawn_camera(mut commands: Commands<'_, '_>) {
    commands.spawn(Camera2d);
}

/// Placeholder panel until the dockable editor layout lands.
fn placeholder_ui(mut contexts: EguiContexts<'_, '_>) -> BevyResult {
    let ctx = contexts.ctx_mut()?;
    let mut viewport_ui = egui::Ui::new(
        ctx.clone(),
        "viewport".into(),
        egui::UiBuilder::new()
            .layer_id(egui::LayerId::background())
            .max_rect(ctx.viewport_rect()),
    );
    egui::CentralPanel::default().show(&mut viewport_ui, |ui| {
        ui.heading("ProceduraSuite");
        ui.label("Edytor budynków. M0: pusty szkielet aplikacji.");
    });
    Ok(())
}
