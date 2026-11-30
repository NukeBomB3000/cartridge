//! The SYSTEM panel, baked again when a row or the palette changes.

use cartridge_gfx::Compositor;

use crate::app::App;
use crate::frontend::lone::Baked;
use crate::list_view::ListView;
use crate::screens::system::{card_face, system_face};

pub(crate) fn sync_system(
    app: &mut App,
    compositor: &mut Compositor,
    panel: &mut Baked<(ListView, u8)>,
) {
    let Some(view) = app.system_view() else {
        return;
    };
    let pal = app.palette();
    let from = (view, app.palette_colour());
    if let Some(baked) = panel.bake(compositor, from, |(view, _)| system_face(view, pal)) {
        app.set_system_panel(baked);
    }
}

/// The rows under the open cart's board, baked again when a row, the cursor or the palette
/// changes.
pub(crate) fn sync_card(app: &mut App, compositor: &mut Compositor, panel: &mut Baked<(ListView, u8)>) {
    let Some(view) = app.card_view() else {
        return;
    };
    let pal = app.palette();
    let from = (view, app.palette_colour());
    if let Some(baked) = panel.bake(compositor, from, |(view, _)| card_face(view, pal)) {
        app.set_card_panel(baked);
    }
}

/// The performance overlay's box, baked again when its lines or the palette change.
pub(crate) fn sync_perf(
    app: &mut App,
    compositor: &mut Compositor,
    panel: &mut Baked<(crate::perf_overlay::PerfLines, u8)>,
) {
    let Some(lines) = app.perf_lines() else {
        return;
    };
    let pal = app.palette();
    let from = (lines, app.palette_colour());
    if let Some(baked) = panel.bake(compositor, from, |(lines, _)| {
        crate::perf_overlay::perf_face(lines, pal)
    }) {
        app.set_perf_panel(baked);
    }
}
