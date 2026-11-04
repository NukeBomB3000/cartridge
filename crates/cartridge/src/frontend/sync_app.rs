//! The open app's modal (PLAYTIME, BATTERY), baked again whenever what it shows or the palette
//! changes.

use cartridge_gfx::Compositor;

use crate::app::App;
use crate::frontend::lone::Baked;
use crate::screens::apps::{app_face, AppView};

pub(crate) fn sync_app(
    app: &mut App,
    compositor: &mut Compositor,
    modal: &mut Baked<(AppView, u8)>,
) {
    let Some(view) = app.app_view() else {
        return;
    };
    let pal = app.palette();
    let from = (view, app.palette_colour());
    if let Some(baked) = modal.bake(compositor, from, |(view, _)| app_face(view, pal)) {
        app.set_app_modal(baked);
    }
}
