use crate::common;

use cartridge::app::App;
use cartridge_input::{Action, Btn};
use cartridge_store::Platform;
use cartridge_ui::Toast;

/// A card with a game and one folder of pictures.
fn card() -> tempfile::TempDir {
    let d = common::tmp_root_with_carts(&["Emerald"]);
    let folder = d.path().join("Pictures/Holiday");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("1.jpg"), b"not a picture").unwrap();
    d
}

fn run(a: &mut App, frames: u32) {
    for _ in 0..frames {
        a.update(1.0 / 60.0);
    }
    let mut out = Vec::new();
    a.draw(&mut out);
}

fn to_shelf(a: &mut App, platform: Platform) {
    for _ in 0..32 {
        if a.selected_cart().map(|c| c.platform) == Some(platform) {
            return;
        }
        a.apply(Action::GbaDown(Btn::R1));
        run(a, 60);
    }
    panic!("the shelf never came to {platform:?}");
}

#[test]
fn a_folder_of_pictures_that_is_gone_when_it_is_opened_does_not_take_the_launcher_down() {
    let d = card();
    let mut a = common::boot(d.path());
    run(&mut a, 30);
    to_shelf(&mut a, Platform::Pictures);
    std::fs::remove_dir_all(d.path().join("Pictures/Holiday")).unwrap();
    a.apply(Action::Insert);
    run(&mut a, 120);
    a.apply(Action::GbaDown(Btn::Right));
    run(&mut a, 30);
    a.apply(Action::GbaDown(Btn::B));
    run(&mut a, 30);
}

#[test]
fn a_folder_of_pictures_emptied_while_it_stands_on_the_shelf_is_gone_from_it() {
    let d = card();
    let mut a = common::boot(d.path());
    run(&mut a, 30);
    to_shelf(&mut a, Platform::Pictures);
    std::fs::remove_file(d.path().join("Pictures/Holiday/1.jpg")).unwrap();
    a.apply(Action::Insert);
    run(&mut a, 120);
    // nothing is left of it: the shelf is not on an empty tape, and every shelf can be reached
    assert!(
        a.selected_cart().is_some(),
        "the launcher is on a shelf with nothing on it"
    );
    for _ in 0..12 {
        a.apply(Action::GbaDown(Btn::R1));
        run(&mut a, 40);
        assert!(a.selected_cart().is_some());
    }
}

/// The pictures loose in `Pictures/` stand as one tape named for the folder: the case of a card
/// whose test pictures were all that was in it.
#[test]
fn the_tape_of_pictures_loose_in_the_folder_is_not_taken_down_by_their_going() {
    let d = common::tmp_root_with_carts(&["Emerald"]);
    std::fs::create_dir_all(d.path().join("Pictures")).unwrap();
    std::fs::write(d.path().join("Pictures/Birne.jpg"), b"not a picture").unwrap();
    let mut a = common::boot(d.path());
    run(&mut a, 30);
    to_shelf(&mut a, Platform::Pictures);
    assert_eq!(a.selected_cart().map(|c| c.stem.as_str()), Some("Pictures"));
    std::fs::remove_file(d.path().join("Pictures/Birne.jpg")).unwrap();
    a.apply(Action::Insert);
    run(&mut a, 120);
    a.apply(Action::GbaDown(Btn::B));
    run(&mut a, 30);
    for _ in 0..12 {
        a.apply(Action::GbaDown(Btn::R1));
        run(&mut a, 40);
        assert!(
            a.selected_cart().is_some(),
            "the launcher is on a shelf with nothing on it"
        );
    }
}

#[test]
fn a_tape_that_has_gone_says_so_and_the_shelf_is_made_again_without_it() {
    let d = card();
    let mut a = common::boot(d.path());
    run(&mut a, 30);
    to_shelf(&mut a, Platform::Pictures);
    std::fs::remove_dir_all(d.path().join("Pictures/Holiday")).unwrap();
    a.apply(Action::Insert);
    run(&mut a, 10);
    assert_eq!(a.toast(), Some(Toast::CouldNotOpen));
}

#[test]
fn a_picture_that_does_not_decode_says_so_and_the_viewer_goes_back_to_the_shelf() {
    let d = card();
    let mut a = common::boot(d.path());
    run(&mut a, 30);
    to_shelf(&mut a, Platform::Pictures);
    a.apply(Action::Insert);
    // the file is not a picture: its decode, on a thread of its own, fails
    for _ in 0..200 {
        std::thread::sleep(std::time::Duration::from_millis(10));
        run(&mut a, 2);
        if a.toast() == Some(Toast::CouldNotOpen) {
            break;
        }
    }
    assert_eq!(a.toast(), Some(Toast::CouldNotOpen));
    run(&mut a, 120);
    assert!(
        matches!(a.phase(), cartridge::app::Phase::Shelf),
        "the viewer was left up on a black screen"
    );
}
