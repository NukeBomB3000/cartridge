use crate::common;

use cartridge::system_config::{performance_for, rows_for, Performance, Row};
use cartridge_input::{Action, Btn};
use cartridge_store::{core_for_platform, system_core, Core, Platform};
use common::tmp_root_with_carts;

fn press(a: &mut cartridge::app::App, b: Btn) {
    a.apply(Action::GbaDown(b));
    a.apply(Action::GbaUp(b));
    for _ in 0..30 {
        a.update(1.0 / 60.0);
    }
}

#[test]
fn a_system_has_the_rows_it_can_set() {
    assert_eq!(
        rows_for(Platform::Gba),
        [
            Row::Core,
            Row::Picture,
            Row::Look,
            Row::Colour,
            Row::Ghosting,
            Row::Performance,
        ]
    );
    assert!(rows_for(Platform::Gb).contains(&Row::Palette));
    assert!(rows_for(Platform::Snes).contains(&Row::Ghosting), "a TV's phosphor");
    assert!(!rows_for(Platform::Snes).contains(&Row::Colour));
    assert_eq!(rows_for(Platform::Nds), [Row::Picture, Row::Performance]);
    assert!(rows_for(Platform::Music).is_empty());
}

#[test]
fn performance_moves_the_floors_a_step_and_max_lets_the_cpu_run() {
    assert_eq!(Performance::Eco.floor_step(1), 0);
    assert_eq!(Performance::Normal.floor_step(1), 1);
    assert_eq!(Performance::Max.floor_step(2), 2, "no step past the top");
    assert_eq!(Performance::Max.cpu_khz(Some(1_200_000)), None);
    assert_eq!(Performance::Eco.cpu_khz(Some(1_200_000)), Some(1_200_000));
}

#[test]
fn select_on_a_shelf_opens_its_system_whose_settings_are_kept_for_every_game() {
    let d = tmp_root_with_carts(&["Emerald", "Fusion"]);
    cartridge_store::write_app_state(
        d.path(),
        &cartridge_store::AppState {
            clock_set: true,
            ..Default::default()
        },
    )
    .unwrap();
    let mut a = common::boot(d.path());
    for _ in 0..30 {
        a.update(1.0 / 60.0);
    }
    a.apply(Action::SelectTap);
    // the cart opens anyway once its faces are given up on
    for _ in 0..120 {
        a.update(1.0 / 60.0);
    }
    assert!(a.core_picker().is_some(), "SELECT did not open the cart");
    // the board, first: right hops the chip to the other core
    let before = system_core(d.path(), Platform::Gba);
    press(&mut a, Btn::Right);
    let after = system_core(d.path(), Platform::Gba);
    assert_ne!(before, after);
    assert_eq!(core_for_platform(d.path(), "Emerald", Platform::Gba), after);
    // down to Colour Correction, on; Ghosting, off; Performance, Max
    for _ in 0..3 {
        press(&mut a, Btn::Down);
    }
    let colour = a.colour_correction();
    press(&mut a, Btn::Right);
    assert_ne!(a.colour_correction(), colour, "Colour Correction did not change");
    press(&mut a, Btn::Down);
    let ghosting = a.lcd_ghosting();
    press(&mut a, Btn::Right);
    assert_ne!(a.lcd_ghosting(), ghosting, "Ghosting did not change");
    press(&mut a, Btn::Down);
    press(&mut a, Btn::Right);
    assert_eq!(performance_for(d.path(), Platform::Gba), Performance::Max);
    let _ = Core::Mgba;
}
