//! Orbit camera: drag to rotate, wheel to zoom, Shift+drag to pan.

use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll};
use bevy::prelude::{ButtonInput, Component, KeyCode, MouseButton, Query, Res, ResMut, Transform, Vec3};
use bevy_egui::EguiContexts;

use crate::view::{CameraRequest, View};

/// Spherical camera around a target point.
#[derive(Debug, Component)]
pub(crate) struct Orbit {
    pub(crate) target: Vec3,
    pub(crate) yaw: f32,
    pub(crate) pitch: f32,
    pub(crate) distance: f32,
}

pub(crate) fn orbit_camera(
    mut cameras: Query<'_, '_, (&mut Orbit, &mut Transform)>,
    buttons: Res<'_, ButtonInput<MouseButton>>,
    keys: Res<'_, ButtonInput<KeyCode>>,
    motion: Res<'_, AccumulatedMouseMotion>,
    scroll: Res<'_, AccumulatedMouseScroll>,
    mut contexts: EguiContexts<'_, '_>,
    mut view: ResMut<'_, View>,
) {
    let over_ui = contexts
        .ctx_mut()
        .is_ok_and(|ctx| ctx.is_pointer_over_egui() || ctx.egui_wants_pointer_input());
    let request = view.camera_request.take();
    for (mut orbit, mut transform) in &mut cameras {
        match request {
            Some(CameraRequest::Frame) => {
                orbit.target = Vec3::new(0.0, 1.2, 0.0);
                orbit.distance = 15.0;
            }
            Some(CameraRequest::Front) => {
                orbit.target = Vec3::new(0.0, 1.5, 0.0);
                orbit.yaw = 0.0;
                orbit.pitch = 0.08;
                orbit.distance = 14.0;
            }
            Some(CameraRequest::Iso) => {
                orbit.target = Vec3::new(0.0, 1.2, 0.0);
                orbit.yaw = 0.78;
                orbit.pitch = 0.6;
                orbit.distance = 15.0;
            }
            None => {}
        }
        if !over_ui {
            let dragging = buttons.pressed(MouseButton::Left) || buttons.pressed(MouseButton::Right);
            if dragging && keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]) {
                let pan = transform.right() * -motion.delta.x + transform.up() * motion.delta.y;
                let scale = orbit.distance * 0.0012;
                orbit.target += pan * scale;
            } else if dragging {
                orbit.yaw -= motion.delta.x * 0.006;
                orbit.pitch = (orbit.pitch + motion.delta.y * 0.006).clamp(-0.1, 1.5);
            }
            orbit.distance = (orbit.distance * (1.0 - scroll.delta.y * 0.08)).clamp(1.5, 60.0);
        }
        let rotation = bevy::prelude::Quat::from_euler(bevy::prelude::EulerRot::YXZ, orbit.yaw, -orbit.pitch, 0.0);
        transform.translation = orbit.target + rotation * Vec3::new(0.0, 0.0, orbit.distance);
        transform.look_at(orbit.target, Vec3::Y);
        view.camera_rotation = transform.rotation;
    }
}
