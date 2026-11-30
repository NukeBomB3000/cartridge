use cartridge_gfx::{canvas, out_h, out_w, set_canvas, Canvas};

#[test]
fn a_canvas_is_named_by_its_size() {
    assert_eq!(Canvas::parse("720x480"), Some(Canvas::WIDE));
    assert_eq!(Canvas::parse(" 640X480\n"), Some(Canvas::FOUR_THREE));
    assert_eq!(Canvas::parse("720 x 720"), Some(Canvas::SQUARE));
    assert_eq!(Canvas::parse("800x720"), Some(Canvas { w: 800, h: 720 }));
    assert_eq!(Canvas::parse("100x100"), None, "too small to lay out");
    assert_eq!(Canvas::parse("4000x3000"), None, "too large to lay out");
    assert_eq!(Canvas::parse("640"), None);
    assert_eq!(Canvas::parse(""), None);
}

#[test]
fn every_panel_cartridge_runs_on_gets_its_own_canvas() {
    assert_eq!(Canvas::for_panel(720, 480), Canvas::WIDE);
    assert_eq!(Canvas::for_panel(640, 480), Canvas::FOUR_THREE);
    assert_eq!(Canvas::for_panel(720, 720), Canvas::SQUARE);
}

#[test]
fn a_panel_up_to_720_high_is_its_own_canvas() {
    assert_eq!(Canvas::for_panel(960, 544), Canvas { w: 960, h: 544 });
    assert_eq!(Canvas::for_panel(1280, 720), Canvas { w: 1280, h: 720 });
    assert_eq!(Canvas::for_panel(0, 0), Canvas::SQUARE);
}

#[test]
fn a_larger_panel_draws_the_largest_whole_fraction_of_itself() {
    // the GKD 350H Ultra's 1600x1440, held as it is read
    assert_eq!(Canvas::for_panel(1600, 1440), Canvas { w: 800, h: 720 });
    assert_eq!(Canvas::for_panel(1920, 1080), Canvas::MONITOR);
    assert_eq!(Canvas::for_panel(1920, 1152), Canvas { w: 960, h: 576 });
    assert_eq!(Canvas::for_panel(2560, 720), Canvas { w: 1280, h: 360 });
}

#[test]
fn the_composite_is_drawn_at_the_whole_scale_the_canvas_takes_onto_the_panel() {
    let gkd = Canvas::for_panel(1600, 1440);
    assert_eq!(gkd.density_for(1600, 1440), 2);
    assert_eq!(Canvas::WIDE.density_for(720, 480), 1);
    assert_eq!(Canvas::SQUARE.density_for(1600, 1440), 2, "with bands, still whole");
    assert_eq!(Canvas::FOUR_THREE.density_for(3840, 2160), 3, "held to the most it pays");
}

#[test]
fn a_composite_read_back_is_the_canvas_each_pixel_the_average_of_its_own() {
    // 4x2 pixels bottom row first, read back at half each way: 2x1, top first
    let px = |v: u8| [v, v, v, 255];
    let rows: Vec<u8> = [0, 4, 100, 100, 8, 12, 100, 100]
        .iter()
        .flat_map(|v| px(*v))
        .collect();
    assert_eq!(
        cartridge_gfx::shrink_flipped(&rows, (4, 2), 2),
        [px(6), px(100)].concat()
    );
}

#[test]
fn the_canvas_cannot_change_once_something_has_drawn_at_it() {
    let current = canvas();
    assert_eq!((out_w(), out_h()), (current.w, current.h));
    assert_eq!(
        set_canvas(current),
        Ok(()),
        "asking again for the same one is fine"
    );
    let other = *Canvas::ALL.iter().find(|c| **c != current).unwrap();
    assert_eq!(set_canvas(other), Err(current));
    assert_eq!(canvas(), current);
}
