//! View state: everything about how the editor looks that is not part of the document.

use std::collections::HashSet;

use bevy::prelude::{Quat, Resource};
use procedura_core::ElementId;

/// Generation stage shown in the inspector and the status bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stage {
    Outline,
    Walls,
    Openings,
    Roof,
}

impl Stage {
    pub(crate) const ALL: [Self; 4] = [Self::Outline, Self::Walls, Self::Openings, Self::Roof];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Outline => "Obrys",
            Self::Walls => "Ściany",
            Self::Openings => "Otwory",
            Self::Roof => "Dach",
        }
    }
}

/// Ribbon tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum RibbonTab {
    Generate,
    Edit,
    View,
    Export,
}

impl RibbonTab {
    pub(crate) const ALL: [Self; 4] = [Self::Generate, Self::Edit, Self::View, Self::Export];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Generate => "Generuj",
            Self::Edit => "Edycja",
            Self::View => "Widok",
            Self::Export => "Eksport",
        }
    }
}

/// A camera move requested by the UI and executed by the orbit system.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum CameraRequest {
    Frame,
    Front,
    Iso,
}

/// Look of the editor window.
#[expect(clippy::struct_excessive_bools, reason = "independent view toggles")]
#[derive(Debug, Resource)]
pub(crate) struct View {
    pub(crate) ribbon: RibbonTab,
    pub(crate) stage: Stage,
    pub(crate) inspector_open: bool,
    pub(crate) shadows: bool,
    pub(crate) night: bool,
    pub(crate) camera_request: Option<CameraRequest>,
    /// Elements whose children are folded away in the browser.
    pub(crate) collapsed: HashSet<ElementId>,
    /// Egui time of the last export, drives the progress button.
    pub(crate) export_started: Option<f64>,
    pub(crate) triangles: usize,
    pub(crate) fps: f32,
    /// Camera orientation, for the axis gizmo.
    pub(crate) camera_rotation: Quat,
    pub(crate) theme_installed: bool,
    /// Area under the ribbon, in egui points; the 3D camera renders only there.
    pub(crate) viewport: bevy_egui::egui::Rect,
}

impl Default for View {
    fn default() -> Self {
        Self {
            ribbon: RibbonTab::Generate,
            stage: Stage::Outline,
            inspector_open: true,
            shadows: true,
            night: false,
            camera_request: None,
            collapsed: HashSet::new(),
            export_started: None,
            triangles: 0,
            fps: 0.0,
            camera_rotation: Quat::IDENTITY,
            theme_installed: false,
            viewport: bevy_egui::egui::Rect::NOTHING,
        }
    }
}
