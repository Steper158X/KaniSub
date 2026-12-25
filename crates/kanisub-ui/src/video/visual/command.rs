//! What the user can ask of the tools on the picture.

use kanisub_core::visual::{Kind, Mode};
use nsh_core::prelude::*;

use crate::{
    editor::{Editor, Modal},
    hotkeys::Where,
    icons::Icon,
    platform::{clipboard, video},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VisualCommand {
    Take(Kind),
    /// Of the vector clip.
    Mode(Mode),
    /// Lines stand still, or move.
    ToggleMove,
    /// Of the place the pointer was at last.
    CopyPlace,
    /// The keyboard goes to the picture, to move handles.
    Keyboard,
    /// Shows the buttons beside the picture, or not.
    Bar,
    Help,
}

use VisualCommand::*;

impl VisualCommand {
    /// From the top of the buttons.
    pub const TOOLS: [VisualCommand; 7] = [
        Take(Kind::Standard),
        Take(Kind::Drag),
        Take(Kind::RotateZ),
        Take(Kind::RotateXy),
        Take(Kind::Scale),
        Take(Kind::Clip),
        Take(Kind::VectorClip),
    ];
    pub const MODES: [VisualCommand; 8] = [
        VisualCommand::Mode(Mode::Drag),
        VisualCommand::Mode(Mode::Line),
        VisualCommand::Mode(Mode::Bicubic),
        VisualCommand::Mode(Mode::Convert),
        VisualCommand::Mode(Mode::Insert),
        VisualCommand::Mode(Mode::Remove),
        VisualCommand::Mode(Mode::Freehand),
        VisualCommand::Mode(Mode::Smooth),
    ];

    pub fn label(self) -> String {
        match self {
            Take(Kind::Standard) => t!("visual.standard"),
            Take(Kind::Drag) => t!("visual.drag"),
            Take(Kind::RotateZ) => t!("visual.rotate_z"),
            Take(Kind::RotateXy) => t!("visual.rotate_xy"),
            Take(Kind::Scale) => t!("visual.scale"),
            Take(Kind::Clip) => t!("visual.clip"),
            Take(Kind::VectorClip) => t!("visual.vector_clip"),
            VisualCommand::Mode(Mode::Drag) => t!("visual.points"),
            VisualCommand::Mode(Mode::Line) => t!("visual.line"),
            VisualCommand::Mode(Mode::Bicubic) => t!("visual.bicubic"),
            VisualCommand::Mode(Mode::Convert) => t!("visual.convert"),
            VisualCommand::Mode(Mode::Insert) => t!("visual.insert"),
            VisualCommand::Mode(Mode::Remove) => t!("visual.remove"),
            VisualCommand::Mode(Mode::Freehand) => t!("visual.freehand"),
            VisualCommand::Mode(Mode::Smooth) => t!("visual.smooth"),
            ToggleMove => t!("visual.toggle_move"),
            CopyPlace => t!("visual.copy_place"),
            Keyboard => t!("visual.keyboard"),
            Bar => t!("visual.bar"),
            Help => t!("visual.help"),
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Take(Kind::Standard) => Icon::Crosshair,
            Take(Kind::Drag) => Icon::Move,
            Take(Kind::RotateZ) => Icon::RotateZ,
            Take(Kind::RotateXy) => Icon::RotateXy,
            Take(Kind::Scale) => Icon::Scale,
            Take(Kind::Clip) => Icon::Crop,
            Take(Kind::VectorClip) | VisualCommand::Mode(Mode::Bicubic) => Icon::Spline,
            VisualCommand::Mode(Mode::Drag) => Icon::Pointer,
            VisualCommand::Mode(Mode::Line) => Icon::Slash,
            VisualCommand::Mode(Mode::Convert) => Icon::Replace,
            VisualCommand::Mode(Mode::Insert) => Icon::PointAdd,
            VisualCommand::Mode(Mode::Remove) => Icon::PointRemove,
            VisualCommand::Mode(Mode::Freehand) => Icon::Edit,
            VisualCommand::Mode(Mode::Smooth) => Icon::Brush,
            ToggleMove => Icon::Route,
            CopyPlace => Icon::Copy,
            Keyboard => Icon::Keyboard,
            Bar => Icon::BarLeft,
            Help => Icon::Help,
        }
    }

    pub fn shortcuts(self) -> &'static [(&'static str, Where)] {
        match self {
            Take(Kind::Standard) => &[("a", Where::Slider)],
            Take(Kind::Drag) => &[("s", Where::Slider)],
            Take(Kind::RotateZ) => &[("d", Where::Slider)],
            Take(Kind::RotateXy) => &[("f", Where::Slider)],
            Take(Kind::Scale) => &[("g", Where::Slider)],
            Take(Kind::Clip) => &[("h", Where::Slider)],
            Take(Kind::VectorClip) => &[("j", Where::Slider)],
            // Aegisub has none for this.
            Keyboard => &[("k", Where::Slider)],
            _ => &[],
        }
    }

    pub fn is_on(self, editor: Editor) -> Option<bool> {
        let visual = editor.video.visual;
        match self {
            Take(kind) => Some(visual.is_on(editor) && visual.kind.get().0 == kind),
            VisualCommand::Mode(mode) => Some(visual.is_on(editor) && visual.kind.get() == (Kind::VectorClip, mode)),
            Bar => Some(visual.is_shown.get()),
            _ => None,
        }
    }

    pub fn enabled(self, editor: Editor) -> bool {
        self.reason(editor).is_none()
    }

    /// Why there is nothing for it to do now.
    pub fn reason(self, editor: Editor) -> Option<String> {
        let visual = editor.video.visual;
        match self {
            Bar | Help => None,
            _ if !video::HERE => Some(t!("visual.not_here")),
            _ if !editor.video.is_open() => Some(t!("visual.needs_video")),
            ToggleMove if !visual.has_line() => Some(t!("visual.needs_line")),
            CopyPlace if visual.pointed.with(Option::is_none) => Some(t!("visual.needs_pointer")),
            _ => None,
        }
    }

    pub fn run(self, editor: Editor) {
        let visual = editor.video.visual;
        match self {
            Take(kind) => visual.take(editor, kind),
            VisualCommand::Mode(mode) => visual.set_mode(editor, mode),
            ToggleMove => visual.toggle_move(editor),
            CopyPlace => {
                if let Some(place) = visual.pointed.get_untracked() {
                    clipboard::write(place.written());
                }
            }
            Keyboard => visual.take_keyboard(editor),
            Bar => visual.is_shown.update(|shown| *shown = !*shown),
            Help => editor.modal.set(Some(Modal::VisualHelp)),
        }
    }
}
