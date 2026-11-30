# Changelog

## Cartridge 1.3.0 (2026-11-30)

The first release under the name Cartridge. On the H700 handhelds it wants BaseOS 1.5.4 or later.
The GKD 350H Ultra (RK3576) is supported: the same build runs on it under BasedOS.

- The emulator thread has its CPU clocked up whenever it runs (the kernel's utilisation clamp,
  util_min 700 of 1024), where the kernel has one. An emulator runs a frame in a burst and sleeps
  to the next, which schedutil read as light work: on the GKD 350H Ultra it left the A72s at
  1.0-1.4 GHz, Snes9x took up to 11 ms a frame instead of 3, and with the frame and its present
  one after the other a light screen look tipped SNES to 56 frames a second. It now holds 60 with
  the scanlines and the CRT. The systems' caps still hold; the H700, its CPU held at its cap
  anyway, is left as it was.

- The CRT and curved CRT looks after crt-gdv-mini-ultra's Trinitron preset: a narrow beam that
  widens where the picture is bright with near-black gaps between the lines, an aperture grille of
  one dark column in three that bright parts show through (where there are three screen pixels to
  a texel or more), a soft glow in the gaps, a little more brightness and saturation, and a
  vignette. gdv itself, ported as it is, drew SNES at 38 frames a second at the GKD 350H Ultra's
  1440x1600; ours reads the texels the CRT read before, and holds 60 there with the GPU at
  500 MHz.

- GBA's ghosting on mGBA is its smart mix: only the pixels that flicker are mixed half and half,
  which the transparency games (F-Zero, Boktai, Wave Race) need. Its accurate LCD ghosting cost
  the GKD 350H Ultra's A72s 3 ms a frame at the GBA's 1.2 GHz cap and dropped games to 54 frames
  a second; with the smart mix they hold 60.
- A game no longer gets stuck slow with its sound stretched. The emulator measured how fast the
  frontend ticked it and gave each frame sound to match, but the ticks wait on the core's frames
  and the core waits on its sound: a hitch as a game started raised the sound, the sound held the
  core back, and the game ran at 55 frames a second with its sound 9 % slow for good. A
  measurement taken while the sound held the core back now counts for nothing and puts the sound
  back to the panel's own period, and any measurement is held within 1 % of that period.

- The shelf, the menus and the apps hold the CPU to 1008 MHz. BaseOS runs the CPU with the
  performance governor, at its top whatever there is to do, and away from a game nothing held it:
  the shelf drew its 60 frames a second at 1512 MHz and 1-3 % load. It still draws 60 at 1008 MHz,
  switching shelves included, at 3 %. A cart going in, its core opening, and a film get the whole
  CPU as before; each change of the cap is logged.

- A performance overlay on SELECT+START: a small box in the top left corner, over the game, the
  menus and the achievements' notices, with the frames a second (the core's in a game, the
  frontend's elsewhere, marked UI), the CPU's load and its fastest clock, and in a game the
  performance mode it plays at; read twice a second. SELECT+START is no longer handed to the game;
  while the card is read-only it still repairs it. Screenshot: `perf-overlay.png`.

- SELECT and X are one screen: a tap of SELECT on the shelf opens the cart over its board, the
  core picked on the board and the system's settings (picture, look, colour, ghosting, palette,
  performance) under it, Up and Down moving between them. The open cart stands at the top of the
  screen, so a tall screen (the GKD 350H Ultra's) shows every row; a 480-row screen shows three
  and scrolls. The core is now
  the whole system's, as the rest was: a game's own core, which X picked, is no longer read, and X
  on the shelf does nothing. A system with no core to pick (PSP) keeps the SYSTEM screen. The
  CONTROLS page, the cheat sheet of the hotkeys, is gone.
  Screenshots `gb-core-board.png` and `ps1-core-board.png` still to be retaken.

- Trackers for play time and battery. Each game's time played (not paused, not asleep), when it
  was last played and how often it was started are kept in `Config/playtime.ini`; PSP games, run
  by PPSSPP, are timed by `launch_frontend.sh` and added when the frontend starts again.
  `battery.sh` writes the battery's figure, its voltage, the charge state and what the handheld is
  doing (shelf, a platform playing, sleep, music...) to `Config/battery.csv` at boot and every five
  minutes, and the frontend adds a line as it powers off, so the drop while the handheld is off
  can be measured.
- The Apps shelf: the handheld's own programs as 3.5" diskettes (a new model, its top right corner
  cut off, a metal shutter with the disc in its window, a paper label with the app's sign and name,
  each app in its own colour), always there. Playtime lists the games played longest first with
  their labels as icons; Battery draws the charge over 24 hours or 7 days with the times off and on
  the charger, the drain while on, the loss the last time it was off and the busiest activities.
  Files hands the screen over to DinguxCommander, built from its source by
  `scripts/build-files.sh` against the Mali SDL PPSSPP uses, run by `files.sh` with the buttons
  read as a game pad through padmap; MENU held leaves it. Screenshots: `apps-shelf.png`,
  `playtime-app.png`, `battery-app.png`, `files-commander.png`.
- The CRT look is even when the picture is stretched. A SNES picture stretched to 480 rows has 2.14
  screen rows to a game line, and the gap between lines was placed from the game's lines, so its
  darkness drifted down the picture in bands. The gaps are now an even rhythm of the screen's own
  rows (as many to a line as the scale rounds to), counted from the picture's top; at a whole
  scale nothing changes. Screenshot: `snes-crt-stretched.png`.
- The screen looks are even at a scale of no whole number. On the 640x480 handhelds the GBA is drawn
  2.67 times, so a game pixel was 2 or 3 screen pixels wide and the grid line, the dots and the
  stripes fell unevenly. The looks are now drawn in cells of whole screen pixels as wide as the
  scale rounds to: at a whole scale (integer scale, the 720x480 handhelds) the game's own pixels, at
  fullscreen or stretched an even mesh of the screen's pixels, the grid line always exactly one
  pixel. Screenshot: `gba-grid-at-640.png`.
- The Settings menu has two levels. START still opens it, now on five categories (Sound, Connections,
  Look, Games & Media, System); A opens a category's page with its rows, B goes back one level and
  from the categories to the shelf. Rows that need a radio the handheld lacks leave their page, and
  a category with nothing left disappears. A screen a row opens (Network, Equalizer, ...) comes back
  to the page it was opened from. Screenshots: `settings.png`, `settings-connections.png`.
- The volume is kept apart for what is plugged in or paired. The speaker and the headphone jack
  had a level each; a USB sound card, Bluetooth headphones or an HDMI monitor now have a third
  (`volume_ext`, `muted_ext`, 70 until it is moved), so that turning the sound down on a pair of
  headphones leaves the speaker as it was, and a USB DAC does not play at the speaker's quiet
  level. `audioroute.sh` writes where the sound goes to `$RUN/cartridge-route`; the frontend and
  `psp.sh` read it, and the gauge wears the headphones for any of them. The equalizer's headphone
  curve applies to them too.
- USB-C audio. A USB sound card on the USB-C port (a DAC, an adapter or headphones; the FiiO KA11 was
  tried) takes the sound from the speaker and the HDMI cable, after Bluetooth: `audioroute.sh`
  finds the card by its USB id and points ALSA's default at it, through a plug so that any rate
  and format does. The port must be a host for the card to be there; that is not yet switched by
  cartridge (it takes a device on the port, or the switch blocks).
- The music player is not put to sleep by shutting the lid: the music goes on, and the sleep it put
  off comes once the player is left with the lid still shut. No open player, music, film, pictures
  or book, counts as quiet for the sleep that comes by itself.
- Each Bluetooth gamepad has its own player and layout, kept by its address in `Config/pads.ini`.
  In Settings > Bluetooth, with the cursor on a paired gamepad, Left and Right choose its player
  (auto, 1 or 2) and L1 and R1 its layout: Nintendo reads the face buttons by place (the right one
  is A), Xbox by their names (the lower one is A). The input side reads the file again as it is
  changed, so no reconnect is needed. A lone pad set to player 1 plays single-player games.
  Screenshot: `bluetooth-gamepad.png`.
- PSP games behave like the others. Holding MENU leaves the game (a tap opens PPSSPP's pause menu):
  `System/psp.sh` saves a state to the last of PPSSPP's five slots and has PPSSPP leave, through a
  keyboard that is not there (`hotkeys`, made on `/dev/uinput`, because PPSSPP takes its hotkeys
  only from a keyboard), and the next start loads the newest state by itself, so a game comes
  back as it was left. Holding the power button or a battery down to 5 % saves and leaves the
  same way and has cartridge power the handheld off when it is back, with the game still in the
  slot, so that the next start goes into it. The player's RetroAchievements work in PPSSPP,
  softcore: its name and token come from `Config/retroachievements.txt` when cartridge's are on.
  The scraper finds a PSP game by the serial in its image's PARAM.SFO (read from an `.iso` or a
  `.cso` without reading it whole) and by its file name, and takes the UMD's own printed face,
  from the region its serial says first, then the drawn disc and the box.
- PSP games run. A on a UMD seats it; the frontend writes the game down in `$RUN/cartridge-handoff`
  and ends, `launch_frontend.sh` runs `System/psp.sh` on it, and starts the frontend again when
  PPSSPP ends (Exit in its pause menu), on the shelf at the same UMD, the screen cleared. PPSSPP
  runs from `System/psp/` on an SDL 2.30.6 built for it by `scripts/build-psp.sh`: Knulli's Mali
  video driver for the H700, with the volume gauge drawn by that driver as cartridge draws it
  (`cartridge --hud-faces` draws every face of it) and the audio thread scaling the sound by the
  volume's square as cartridge does, so the volume keys work in PPSSPP, kept in
  `Config/cartridge.state` as ever, one level for the speaker and one for the headphones' jack.
  `padmap` reads the handheld's buttons from its driver, so the buttons and the sticks of every
  handheld are a pad's. The picture is the PSP's shape across the panel, its menus smaller, and
  its saves and save states are in the card's `Saves/PSP` and `States/PSP`.
- Bluetooth pads. A pad that connects stands as an input node of its own and its buttons act as
  the handheld's: Linux's button layout (south, east, shoulders, triggers) is read as such, the
  sticks and triggers as the handheld's sticks and L2/R2, and a pad that goes away, or comes
  again, is dropped and found again within a second. A pair of Bluetooth headphones' volume keys
  turn the volume too.
- Two players. A second pad plays as player two in any game that has two: with one Bluetooth pad
  the handheld is player one and the pad player two; with two pads the first to connect is player
  one, as the handheld is, and the second player two. The menus take any of them.
- A shelf for the PSP. A game under `Games/PSP/` (`.iso`, `.cso`, `.pbp`) stands as a UMD in the
  real shell's shape, traced from a photograph: 64 by 63 mm and 4.2 mm thick, a half circle across
  the top, straight sides and a gently curved foot, the shell pale grey. The big round window
  shows the disc: ScreenScraper's scan of it (system 61) fills the window as a circle, and a game
  without one gets a mini disc of its own, its print in a colour taken from its name, a silver
  rim, the pale sticker round the spindle hole and the name under it. Running them follows.
  Screenshot: `shelf-psp.png`.
- Home Wi-Fi is no longer dropped each time a game ends. `link.sh link down`, which cartridge asks
  for when a game ends whether it used a link or not, paused home Wi-Fi and resumed it, so the
  connection went and came back several seconds later; with no link up it now does nothing.
- Bluetooth audio. Headphones or a speaker that connect take the sound from the handheld's own
  speaker, in a game, in a film or in music, and give it back as they go. `System/audioroute.sh`
  writes `~/.asoundrc` for bluealsa (started with the radio) or the HDMI transmitter, the audio
  output opens again where it now points, and one that was lost is opened again, not left silent.
- Holding MENU leaves the book reader, the picture viewer, the video player and the music player,
  as holding it ejects a game; a short MENU press and B still do too.
- The reader sets the page in whole lines. The line at the top and the foot of a page was drawn
  half; now the page always begins on the start of a line, a line that would be cut is left for
  the next page, and every move (a line, a page, back, to the end) lands on a line. A change of
  the text size (L2 and R2, the same eight sizes as the guide, kept) shows its figure, `TEXT SIZE
  4 / 8`, in the foot for a moment.
- The picture viewer lays nothing over a picture by itself any more: A shows the name and place,
  and A hides them again.
- Pictures and books, on shelves of their own after the video's. A folder of pictures under
  `Pictures/` stands as a Polaroid wearing its first picture, the folder's name written on its
  chin; A on a folder with folders goes in and B comes out, and a folder of pictures opens the
  viewer: Left and Right (L1, R1) turn to the picture before and after, A shows its name and place
  for a few seconds, Y or SELECT+Y fits the picture to the screen or stretches it, B closes. JPEGs
  are decoded no bigger than the screen needs (a 24 megapixel photo is read at an eighth of its
  size) and turned upright by their Exif data, PNGs too. Where the folder was left is kept; a long
  A starts again. A book (`Books/*.epub`, `.txt`) stands as a hardback with its own cover, a round
  spine on the left and a page block set back from the boards, its leaves lined across the sides.
  Screenshot: `pictures-polaroid.png`.
- The book reader. A on a book opens it in the guide's type: Up and Down move a line (kept
  moving while held), Left, Right, L1 and R1 turn a page, L2 and R2 make the text smaller or
  larger. SELECT+Y, the picture-size hotkey, switches a dark page on or off, and SELECT+X turns the
  screen a quarter (clockwise, back, upright) to read upright: the d-pad turns with the page. The
  place, the size, the dark and the turn are kept, and a long A starts the book from its top.
  EPUB covers are cut from the book to `Labels/Books/.covers/`; a card's own
  `Labels/Books/<name>.png` takes their place.
- The VHS tapes show their tape: a roll round each reel, one thick and one thin, as much on a side
  as the tape's name says, and always the same for a name.
- A video player. A on a VHS tape plays the video (a folder of videos plays from the one that was
  picked on, and L1 and R1 go to the one before and after). The picture is decoded by FFmpeg,
  scaled to the screen, and the sound is the clock the picture is shown by. MP4, MKV, AVI, MOV,
  WebM, TS and MPEG, H.264, HEVC, MPEG-4, VP8 and VP9 with AAC, MP3, AC3, FLAC, Vorbis or Opus.
  Measured on the RG40XX H: a 1080p30 H.264 video decodes at 2.2 times its own speed, using about
  40% of the four cores, and drops two frames in three hundred. A pauses and plays, Left and
  Right jump ten seconds, Up and Down a minute, X picks the next sound track, Y fits the picture
  to the screen or stretches it, B stops. A panel with the name and place shows while paused and
  for a few seconds after a press. `System/ffmpeg` is FFmpeg 7.1.5 built from its own source,
  LGPL, no GPL parts: `scripts/build-ffmpeg.sh` checks the source's signature and builds it.
- Where a film or an album was left is kept (`Config/media_resume.ini`) and a short A goes on from
  there; a long A (as for a game) starts again from the beginning. A film that was all but
  watched starts again of itself. The place kept is never written over before a picture of the
  film has been shown (it showed 0 until then, so a quick stop lost it), and it is also kept when
  the handheld goes to sleep or restarts for a cable.
- A long name no longer gets cut. On the shelf the name under the carts scrolls through the row
  when it is wider than it: it waits, runs to its end, waits there and starts over. The labels of
  the tapes and the VHS cassettes set a long name on a finer grid, down to nine pixels, so the
  whole of it stands on the label. Screenshot: `video-vhs-shelf.png`.
- A Video shelf, after the Music shelf, with the same folders: the folders of `Videos/` stand as
  VHS cassettes in 3D, after a photo of a JVC tape: a black shell with the ridged lid and the
  ridged panel along its foot, the two reel windows cut right through it with the reels standing
  in them, and a black label with the folder's name in gold. A goes into a folder with folders in
  it, B comes back out. A video is a tape of its own, the file's name on its label, and a folder
  of just one video plays it; the player comes next. Y colours a tape as it does a game.
  Screenshot: `video-vhs-shelf.png`.
- Music on tapes, with a player. The folders of `Music/` stand on a new Music shelf, after the
  last system, as compact cassettes in 3D: black plastic, a white writing strip with the folder's
  name, a coloured band with the window, the hubs as real holes through the shell (as are the four
  in the head's trapezoid), guide rollers and five screws, after a photo of a Denon DX1. On a tape
  whose folder has folders in it A goes into it, the shelf then showing those, and B comes back
  out; a folder with only songs in it is a tape to play: A starts its songs (MP3, FLAC, OGG, WAV,
  AAC and M4A, decoded with symphonia) in order, and the NOW PLAYING screen shows the song, its
  place in the tape and the time. A plays and pauses, Left and Right jump ten seconds, L1 and R1
  go to the song before and after, B stops. The player keeps the handheld awake, as a game does,
  but dims the screen after 30 seconds unused and puts the stick lights out; a press brings both
  back. Y gives a tape its colour, clear or glitter plastic as it does a game. Screenshots:
  `music-tape-shelf.png`, `music-tape-album.png`, `music-player.png`.
- The stick lights of the RG40XX V and H and the RG CubeXX, dark under BaseOS, can be switched on:
  Settings > Theme > Stick Lights is Off, Theme (the theme's colour, as bright as the display, so
  they dim with it) or Colour, which opens Light Colour (nine colours) and Light Brightness (10 to
  100 %). They go dark while the handheld sleeps and come back on waking. `System/rgb.sh` drives
  them through the lights' controller on UART5. The rows only show on a handheld that has the
  lights. Screenshot: `theme-stick-lights.png`.
- The sticks of a handheld that has them (RG40XX V and H, RG CubeXX) are real analog sticks to a
  game that reads them: PlayStation games on PCSX ReARMed and on SwanStation get a DualShock whose
  left and right sticks are the handheld's, as they move, not a d-pad pushed all the way. While
  such a game is running and nothing is open over it the sticks no longer also press the d-pad; on
  the shelf, in the menus and in the game menu they steer as the d-pad still. A handheld with no
  stick keeps pushing the DualShock's left stick with its d-pad.
- L3 and R3, the sticks pressed in, reach the game: a DualShock's two thumb buttons, and the
  touch button of the DS.
- Tested on an RG40XX V: it reports its one stick on the axes Z and RX, which steer as the d-pad
  in the menus and in games as the CubeXX's do, and it takes the same build as the other 640x480
  handhelds. BaseOS names both RG40XX models `rg40xxh`.
- Screenshots of the screen looks on a 640x480 RG40XX V: `crt-md-plain.png`, `crt-md-scanlines.png`,
  `crt-md.png`.
- Every cart and disc has a back now. Seen from behind (the new twirl shows it) the models were
  open: only the face and the sides were drawn. The back is the plastic of the cart's own shell,
  moulded the way each one is: a shallow recess with small print and grip ridges, screw wells on
  the Game Boy, SNES and NES, ridges on the HuCard, Mega Drive and Master System. A PlayStation
  disc turns over to its silver data side with the light across it. Screenshots:
  `cart-back-gb.png`, `cart-back-snes.png`, `cart-back-nds.png`, `cart-back-nes.png`,
  `cart-back-pce.png`, `disc-back-ps1.png`.
- A cart with no label scan is labelled better: its title is set as big as the label has room for
  (three sizes on the pixel grid, from the old size to three times it), on as many lines as fit
  instead of being cut after three, and in a bolder stroke. The label has a lit-from-above
  gradient, a double frame and a shadow under the lettering. A disc's title is set bigger when it
  is short and ends in two dots when it is too long. Screenshot: `label-without-artwork.png`.
- The PlayStation discs on the shelf do all the tricks too: the cartwheel turns them in the
  screen as well as their own spin.
- The carts on the shelf have more to do. The one in the middle, left alone for three seconds,
  starts a trick and does another every few seconds in a random order: a full twirl showing its
  back, two hops, a quick shake, a look aside, a cartwheel in the screen. A cart that comes to its
  place bounces as it lands, and the ones beside it float a little each out of step. A scroll
  ends a trick at once. Screenshot: `cart-twirl.png`.
- The picture no longer stands still each time sound comes back after a few quiet seconds. The
  audio device is let go after three seconds of silence and opened again with the next sound,
  which takes longer than the sound ring holds; the emulator, pushing sound into a ring nothing
  was draining, waited 50 ms for it (a stall of four frames, with a good deal of sound dropped) at
  every release and every reopen, as a video with pauses in its sound showed. The emulator no
  longer waits for a device being opened or closed.
- OpenGL is gone: SwanStation draws in software and the frontend no longer makes a GLES context for
  a core, hands one to it, reads its frames back or holds the GPU at its top clock. On the RG SP
  the readback alone cost 7.4 ms of a 16.7 ms frame. The renderer is no longer among SwanStation's
  options and an old choice of it in `Config/core_options.ini` is not read.
- SwanStation draws in software now, on a thread of its own, at the PlayStation's own size. On the
  RG SP that runs a 3D scene of 007 at 138 frames a second where the OpenGL renderer runs it at 61
  (headless), and in the game the OpenGL path costs 7.4 ms of every 16.7 ms frame in reading the
  picture back from the GPU and let the sound run dry.
- A PlayStation game on a CHD no longer takes the frontend down when RetroAchievements is signed
  in: the track handle's first word, which tells it from the default reader's, was not first in
  its struct (`repr(C)`). The hash is now made for such a game as for any other.
- A file named TRACE at the card's root has cartridge write what its audio and pacing are doing to
  cartridge.log, once a second or so, for finding why a game stutters.
- R2 in a Nintendo DS game goes round the screen layouts (Top Dominant, Top Only, Bottom Only,
  Vertical, Horizontal, Picture in Picture), each kept as the options menu keeps it, in place of
  fast forward, which a DS game does not have. L2 still swaps the screens; Controls says both.
- Nintendo DS runs on a core of its own: DSperate's thread layout, which its own frontend has and
  its libretro one lacked, is on. The emulation thread has one core to itself, the 2D engines and
  3D bands two more, and the frontend's threads (audio, video, drivers) the first, so the one
  thread that is always busy is no longer moved about by the others. On CTGP - Nitro in a race,
  where the core had no room to spare (59 to 63 frames a second against 59.8), it comes to 71.
  Switch it off with the core option Thread Layout, which takes effect at the next start.
- The game menu's three tabs show the battery in the top right corner, a small cell filled to the
  charge with its figure (a + while it charges, red at 15 % and under); how far down the page is
  moved to the right of the keys' band. Its ground is a little see-through, so the game under it
  can still be made out.
- An earned achievement buzzes the motor for 120 ms as its panel comes up, in a game too, and
  not with Rumble off in Settings.
- A game with no guide says what its file is to be called, as the card has the game's name:
  `Guides/GB/Adventure Island.txt` or `.html`, or a folder of that name for several
  (`screenshots/game-menu-no-guide.png`). RetroAchievements' own warning about an unknown
  emulator is no longer listed among a game's achievements.
- A game held under the game menu right after it started no longer leaves the note that it took
  cartridge down: a restart then showed "last start failed" for a game that had run.
- The game menu's ACHIEVEMENTS tab shows each achievement's badge beside its title, points and
  description, grey while it is locked and in colour once earned, and lists the earned ones first,
  the newest of them first. The badges come in as the handheld fetches them and the list is
  laid out again with each.
- L and R are the game's on every system. The Game Boys and the Game Gear no longer keep them for
  the picture's size: SELECT+Y steps it there as everywhere.
- The bezel's body is darker, `#0e0e0e` instead of `#191919`, wherever a picture leaves it bare.
- The shelf is plainer: the two corner actions (SELECT CONTROLS, START SETTINGS) are gone from the
  bottom bar, leaving the system's pill; the top bar has no ground or rule, only its icons and
  figures on the background; and the cart the shelf rests on stands 12 % bigger than the ones
  beside it, keeping that size as it goes in.
- The system's name is gone from the bottom of the shelf: the carts say it. The game's title stands
  there instead, lower, in the theme's cream over a soft shadow between two thin rules that end in
  a diamond; the letter jumped to and Five Games' PICK count still show, in a pill over it
  (`screenshots/shelf-title.png`).
- The top bar shows RetroAchievements where it showed "ssh": a trophy, lit while the account is
  signed in, dim while it is not, and not there with RetroAchievements switched off.
- Settings is one list, SETTINGS, with no CONFIGS and GENERAL panels: Equalizer, 5 Games, Rumble,
  Labels, Achievements, Date & Time, Network, Bluetooth, Theme, Sleep, About.
- About names @NUKEBOMB3000 as the author of Cartridge.
- The boot opener, the terminal that told the handheld's memory, chip and battery over the first
  frames of the shelf, no longer plays: the boot logo goes straight to the shelf.
- The game menu on a short MENU press has three tabs that L1 and R1 turn between: GUIDE (as
  before, now opening for a game with no guide too, where it says where to put one),
  ACHIEVEMENTS (the game's list, unlocked first, with points) and SETTINGS (brightness, blue
  light, volume, screen look, picture size, the Game Boy palette, ghosting, colour correction,
  rumble, then the running core's own options; Up and Down choose, Right steps a value on and
  Left back, each kept at once). Left and Right still page the guide and the achievements
  (`screenshots/game-menu-achievements.png`, `screenshots/game-menu-settings.png`).
- RetroAchievements, softcore only, ported from nickclyde's slot-plus through fragilesilver's
  slot-fragile (rcheevos 12.5): Settings > Achievements takes the player's own account on the
  keyboard screen (Y logs out) and switches the service on or off. A signed-in game is followed
  by its core's memory and unlocks, the game's progress and completion pop up across the top in
  the theme's colours, with their badges; they queue while a game is still booting and are sent
  once back online. The password is kept only until the first sign-in has handed back a token.
  Hardcore is not offered, so saves, states, rewind and fast forward all work.
- The handheld sleeps by itself after ten minutes without a press and powers itself off three
  minutes into any sleep, the lid shut, POWER tapped or idle alike. Settings > Sleep sets both:
  SLEEP AFTER (never, 1, 2, 5, 10, 15, 30 minutes) and POWER OFF AFTER (never, 1, 3, 5, 10, 30,
  60). A sleep the handheld fell into by itself wakes on any button; a shut lid only when it
  opens. No sleep while a link game runs or labels are fetched (`screenshots/sleep-settings.png`).
- Fast Forward and Fast Forward Sound are gone from Settings to make room: it is always 6X, with
  no sound.
- The shelf opens on the cart it was left on when no game is to resume. The cart, its system and its
  place on the shelf are kept in the state file two seconds after the shelf comes to rest, and when
  the handheld goes to sleep or off. If that game is gone from the card, the shelf opens at the same
  place on that system's shelf, or on its last cart if the shelf got shorter, or as it always did if
  the system has no games left.
- The boot logo's cart has a label after Apotris's: CARTRIDGE in bevelled tetromino blocks on a dark
  playfield, over a skyline of settled pieces (`screenshots/boot-logo.png`).
- The autosave writes a game's save every minute but its resume state only every five, each only
  when it changed: a state runs to megabytes, and writing one every minute wore the card for
  little. Ejecting, sleeping, closing the lid and powering off still write both at once.
- Y on the shelf colours the cart: twelve pigments after slot-fragile's (Ruby Red, Sapphire Blue,
  Emerald Green, Gold, FireRed, LeafGreen, Jet Black, Atomic Purple and others) in solid, clear
  or glittered plastic, the cart taking each change at once; kept in `Config/cart_shell.ini`,
  ORIGINAL taking its own colour back.
- Game Boy and Game Boy Color games run on Gambatte, built here from its source: on the RG SP it
  takes 40 to 56 % less of the CPU than mGBA for the same game, so the battery lasts. A Game Boy
  only game runs on the original Game Boy, where the palettes (SELECT+L2/R2) colour it; without
  one it is coloured as a Game Boy Color would. mGBA stays a press of X away on the shelf, on a
  Game Boy board of its own (DMG-BEAN-02's look), and link play asks for it.
- Nintendo DS games, from `Games/NDS`, on DSperate, built here from its source with frameskip
  (Auto while the sound runs short): both screens in one picture, the top one large. R2
  fast-forwards as on the other systems and L2 swaps the screens; there is no stylus. SELECT+MENU in a DS game opens a pause menu after DSperate's own: save
  and load a state, the save states, OPTIONS (screen layout, the gap between the screens and
  frameskip, each change taken at once and kept in `Config/core_options.ini`), resume and quit.
- The core picker opens a PlayStation disc on the console's own mainboard, PU-18's look: the
  game's title on the CPU, the RAM and the BIOS above the sockets, the CD drive's connector
  below. A game named as one on another shelf, 007 on the Game Boy Color and on the
  PlayStation, no longer opens on the other one's board.
- PlayStation games can run on SwanStation (the libretro DuckStation) as well as PCSX-ReARMed:
  X on the shelf picks it, given `System/swanstation_libretro.so` and a real BIOS in BIOS/.
  It draws in software, on a thread of its own, at the PlayStation's own size: on the RG SP that
  runs full speed. PCSX stays the default.
- A game holds the CPU to what its system needs, so the handheld runs cooler and longer: 720 MHz
  for the Game Boy, Game Boy Color, Game Gear, Master System, NES and PC Engine, 1008 MHz for
  the Mega Drive, 1200 MHz for the GBA, the whole 1512 MHz for the SNES and the PlayStation.
  Fast forward, rewind and the menus get it all. Measured on the RG SP: a Game Boy core needs
  under half a core even at 480 MHz.
- The CRT looks follow the game's own lines: a scanline to each, a PlayStation picture of 480
  lines shown as the fields a TV drew it in, the beam soft across and widening where bright,
  and the aperture grille only as strong as the screen has pixels for. PlayStation games no
  longer come out under a coarse, coloured mesh.
- SELECT+B gives the TV systems ghosting too: each frame shown blended with the last, as a
  TV's phosphor lingered, so flicker drawn as transparency shows. Off until switched on, kept
  apart from the handhelds' LCD ghosting.
- Theme: nine more colours (Black, Indigo, Sky, Mint, Olive, Rose, Coral, Brown, Wine), all in
  order round the colour wheel after the neutrals, and five
  backgrounds after real handhelds: Game Boy (its dot matrix), DS (the DS Lite menu's lines),
  3DS (stripes), PSP (the XMB's waves, drifting round seamlessly) and Switch (its grid of rounded
  tiles).
- A 5-band equalizer (150 Hz, 400 Hz, 1 kHz, 2.5 kHz, 6 kHz, ±12 dB) in Settings, in Colour
  Correction's place (SELECT+A still switches that): one setting for the speaker and one for
  headphones, presets Flat, Speaker, Bass and Clear on Y, and a test sound on A, the card's
  `System/eq-test.wav` (16-bit stereo, 48 kHz) or a built-in one.
- The game guide takes its colours from Settings > Theme > Colour: the page in the theme's
  darkest tone, the bands a panel's, headings and tables in its lighter tones.
- The boot logo is a Game Boy Advance cart with Cartridge on its label (`task bootlogos:cart`).
- Brightness has 20 steps instead of 9, smallest at the dim end, and its lowest step keeps the
  backlight on, as dim as it goes; only the closed lid turns it off. A brightness saved on the
  old scale is carried over to the nearest new step.
- omega-zero is now Cartridge: the program is `System/cartridge`, its log `cartridge.log`, its
  settings `Config/cartridge.state` (taken over from `Config/omega-zero.state` at the first
  start), with a new logo on the boot screen. Copy the new `System/` over the old one; the old
  `System/omega-zero` can be deleted.
- Game guides: a short MENU press in a game opens its walkthrough over the paused game, from
  `Guides/<system>/<game>.txt` (or `.html`/`.htm`), matched by name with brackets and case left
  out; several guides go in a folder named as the game, X steps through them. L1/R1 or
  Left/Right turn a page, Up/Down scroll and keep scrolling while held, L2/R2 make the text
  smaller or larger (8 sizes), B or MENU close it. A double MENU press still opens the save
  states. Hard-wrapped TXT prose is joined back into paragraphs (a word split by a hyphen made
  whole), tables and ASCII art keep their columns in a fixed-width face shrunk to fit across,
  decorated and underlined lines become headings; HTML shows its headings, paragraphs, lists,
  tables and `<pre>` blocks and drops scripts and styles. The place in each guide and the size
  are kept in `Config/guides.txt` and survive restarts and size changes. A game without a guide
  says so with a toast. Text is set in DejaVu Sans and DejaVu Sans Mono.
- Rumble works again: the ANBERNIC-keys driver drops the motor's effect when another handle on
  its node closes, so it is armed again at the start of each buzz. Each buzz runs at least
  100 ms, so a game's taps are felt, and at most 150 ms.
- Rumble in Settings is OFF, LOW, MED or HIGH. The motor knows only on and off, so LOW and MED
  switch it on for 35 and 60 % of each 20 ms.
- The launcher rumbles too: a tick as the shelf moves on, a thump as a cart seats, as it comes
  out and as the handheld powers off.
- PlayStation games get a DualShock, the pad that rumbles; the d-pad also pushes its left stick,
  so a game in analog mode plays on a handheld without one.
- RG CubeXX: both analog sticks steer as the d-pad, on the shelf, in the menus and in games,
  pressing past half their reach and letting go under a quarter so a stick held near the edge
  does not chatter. Real analog values for the cores are still to come.
- RG CubeXX: on its square screen the shelf and the open cart stand in the middle between the
  bars instead of down by the footer. 640x480 and 720x480 are unchanged.
- Overlays for 720x720 can be drawn per picture size as for the other panels:
  `Overlays/GB/720x720-actual.png` and so on. At Aspect a Game Boy game fills the square's
  width, so it has no room for one.
- Five Games: 5 GAMES in Settings picks up to five games right on the shelf, across every
  system (A marks a cart, START keeps them, B gives up), and from then on the handheld shows
  only those, on one shelf of their own, across restarts. The pill counts the games picked; a
  sixth, or START with none, is refused with a toast saying so. A on 5 GAMES again changes
  them, the games kept coming up marked; left or right on it switches Five Games off.
  It is for playing a few games rather than scrolling through hundreds. It takes LCD
  Ghosting's row, which SELECT+B still switches in a game.
- Holding POWER in a game saves it where it is and powers off at once, with no menu; on the
  shelf and in the menus it opens the power menu as before. In a link session it is refused.
- The shelf names the selected game over the bar across the bottom, its file's name without
  its tags in brackets, "Legend of Zelda, The" said as "The Legend of Zelda".
- CONTROLS names every hotkey: X and Y held for turbo, SELECT+START for the card repair and, on
  the Game Boy, SELECT+L2 R2 for its palette.
- A card the kernel made read-only after an error no longer keeps omega-zero from starting:
  its log goes to /tmp instead, and omega-zero comes up to offer SELECT+START to repair it.
- A curved CRT for the television's consoles, after the CRT on SELECT+X: the picture bowed
  out to rounded dark corners, its scanlines following the bow.
- Game Gear and Master System games, on Genesis Plus GX as the Mega Drive's: `Games/GG` takes
  `.gg` and `Games/SMS` `.sms`, with Labels, Overlays, Saves and States beside them and labels
  from ScreenScraper. Each stands on the shelf as its own black cart, the Game Gear's wide with
  its top corners cut, the Master System's tall with grip ridges. A Game Gear game is laid out as
  a Game Boy game is, 3x at its actual size over the body, with the handheld looks on SELECT+X,
  LCD ghosting on SELECT+B and the picture size on L1 R1; a Master System game as a television's
  console, twice its lines, with scanlines and CRT. 1 and 2 are B and A, X and Y turbo.
- An overlay can be drawn for one picture size: `Overlays/<system>/640x480-actual.png` or
  `-aspect.png` comes before `640x480.png`.
- A Game Boy game at its actual size is its 160x144 window at 3x on the top edge over the body,
  with the console's wordmark below, as a GBA game stands, rather than the whole GBA frame.
- Simpletex is jdgleaver's simpletex_lcd, and Transparent zfast_lcd under an unlit LCD after
  Pixel Transparency; LCD ghosting on mGBA fades each frame into the next.

- Game Boy only games can be drawn in any of mGBA's 48 palettes: SELECT+R2 and SELECT+L2 step
  through them in a game, from Auto, the Game Boy Color's own colouring as before, through
  Grayscale, DMG Green and GB Pocket to the Super Game Boy's. A game opened in a palette takes
  another at once; the step to or from Auto takes at the next start, as the toast says. The
  choice is kept. On the Game Boy's controls page it takes the line of L1 R1, which still
  change the picture size.
- Games start sooner: resting on a cart on the shelf for half a second reads its ROM ahead into
  memory, so inserting it no longer waits on the card. A PlayStation disc is left alone.
- When the card turns read-only, a toast says so every 10 seconds, and SELECT+START repairs it:
  omega-zero hands the card to repair.sh, which unmounts it, runs fsck.fat or fsck.exfat until
  it comes back clean and reboots; the next boot says whether it worked. It waits for 20 %
  battery unless the handheld is charging. SELECT+START is only taken while the card is
  read-only. fsck.exfat is built from exfatprogs, its source shipped beside it.
- If omega-zero stops responding with the lid closed, a watcher apart from it powers the handheld
  off a minute after omega-zero would have, unloading the Wi-Fi driver and syncing first.
- The speaker no longer buzzes while nothing plays: omega-zero lets go of the audio device after
  3 seconds of silence and takes it back when sound starts, retrying a device the BaseOS startup
  sound still holds.
- The card is written less: the resume state only when it changed, the boot partition only when
  the boot logo changes, and temporary files a power cut left half-written are cleared at boot.
- Game sound is resampled to 48 kHz through a windowed sinc instead of linearly to 32768 Hz, so
  high frequencies no longer fold back as grit; mGBA benefits most.
- A Game Boy cart's clock is kept in its .sav after the save RAM, as other emulators write it,
  so Pokemon Gold, Silver and Crystal keep their time.
- Loading a state while a GBA game is saving to a 128 KB flash chip, as Pokemon Ruby, Sapphire
  and Emerald and Super Mario Advance 4 have, no longer writes the save into the wrong half of the
  chip: mGBA keeps the chip's bank through the load (slot's patch).
- Pokemon Pinball: Ruby & Sapphire rumbles: mGBA answers the game's Game Boy Player check.
- The boot goes from the bootloader's logo straight to the shelf: the NOM ENGINEER terminal and
  its fades, some twelve seconds, are no longer played. A start that failed still says so.
- The GBA and Game Boy games blend each frame with the last, as the LCDs they were drawn for
  blurred them, so a game that flickers a sprite to draw it see-through, as F-Zero and the Boktai
  games do, shows it as it was meant to be seen. mGBA mixes the two frames and gpSP its frame
  mixing. It is on by default: LCD Ghosting, under Colour Correction in CONFIGS, turns it off, as
  does SELECT+B in a game.
- The RG SP and the RG34XX SP calibrate their panels as omega-zero starts: the display engine
  takes a measured table of each panel's colours, its black and white points among them, and
  applies it after everything is drawn, to the games and the menus alike, at no cost a frame.
  The tables are inside omega-zero; nothing new goes on the card.
- On the RG SP, the RG34XX SP and the RG34XX, the panel runs at 120 Hz, which takes about half a
  frame off the wait between a frame being drawn and being shown. omega-zero only asks for it
  where BaseOS names one of those handhelds and the device tree names its panel, reads it back
  once set, and goes back to 60 Hz if it does not read back. A game still runs at its own speed:
  at 120 Hz omega-zero keeps its own clock, ticking a game once a frame of its own and showing
  each frame at the next refresh. The panel is set again when the lid opens; one that refused it
  or lost it is written down in `Config/omega-zero.state` as `high_refresh=0` and kept at 60 Hz
  from then on, and setting that by hand keeps any panel at 60 Hz.
- SELECT+Y goes round a Game Boy, Game Boy Color or GBA game's picture sizes, as on the other
  systems, kept per system: as it was always drawn, its own shape as large as the screen holds (a
  GBA game 640x427 on a 640x480 screen, a Game Boy game 533x480), and stretched over the whole
  screen. L1 and R1 on the Game Boys still stretch and unstretch.
- A handheld game has four hotkeys under SELECT: A the colour correction, B the LCD's ghosting,
  X the screen look and Y the picture size.
- Three more handheld looks on SELECT+X, each one pass: Simpletex, pixels printed over grained
  paper; Transparent, light pixels letting a pale LCD background through with dark ones casting
  a shadow on it; and, on the Game Boy only, DMG, its four greens over a faint grid.
- A handheld's look Off draws the picture with nothing over it; the LCD mask no longer stayed
  over it at 3x.
- A game ScreenScraper knows but has no scan of the label for wears its box's front instead, cut
  to its label, rather than its name; a PlayStation disc tries the face ScreenScraper draws of it
  first.
- SELECT+X in a game steps through screen looks for its system, kept per system in
  `Config/shader.ini`: off, LCD, grid and dot for the Game Boys and the GBA, ported from slot's
  ports of the libretro shaders, and off, scanlines and CRT for the television's consoles.
- The picture size SELECT+Y (or L1 and R1 on the Game Boys) picks is kept per system in
  `Config/video_mode.ini`, not per game.
- PlayStation labels whose discs ScreenScraper numbers are fetched again. Their names carry the
  disc's number in brackets, `support-texture(us)[1]`, which curl read as a range and refused, so
  the sync counted them as having no scan.
- Mega Drive and Genesis games play from `Games/MD`, as `.md`, `.gen` or `.bin` images, on
  Genesis Plus GX (free for non-commercial use only), which ships with its source in
  `System/licenses/`. A, B and C are on Y, B and A, as on most handhelds, and the core picks a
  three or six button pad for each game; a six button game finds X, Y and Z on L1, X and R1.
  The picture is twice its 320 pixel lines, 640x448, or 4:3 or stretched on SELECT+Y. Titles
  and regions come from the cart's header, labels from ScreenScraper.
- A Mega Drive game stands on the shelf as the black Mega Drive cart of Japan and Europe, 112 by
  130 mm with its top corners rolled round, and an American one as the squarer Genesis cart, 110
  by 135 mm with grip ridges across its top; its label from ScreenScraper is taken from the
  region of the cart it stands as. `cart_shell.ini` takes `megadrive` and `genesis` for either
  shape.
- NES games play from `Games/NES`, as `.nes` iNES images, on FCEUmm (GPL-2.0), which ships with
  its source in `System/licenses/`. The picture shows the 224 lines a television did and is laid
  out as the SNES's; held X and Y are turbo A and B, as on the handhelds. Labels come from
  ScreenScraper, an image asked about with its iNES header and without.
- An NES game stands on the shelf as the grey Game Pak, 120 by 133 mm, and a Japanese one as a
  Famicom cart, 108 by 71 mm, in a colour of its game's own as the real ones came; its label
  from ScreenScraper is taken from the region of the cart it stands as. `cart_shell.ini` takes
  `nes` and `famicom` for either shape.
- PC Engine games play from `Games/PCE`, HuCards as `.pce` files, on Beetle PCE Fast (Mednafen's
  pce_fast, GPL-2.0), which ships with its source in `System/licenses/`. The picture is laid out
  as the SNES's, twice its size, 4:3 or stretched with SELECT+Y, and labels come from
  ScreenScraper.
- A PC Engine game stands on the shelf as a HuCard, 54 by 85 mm, its label across most of its
  face: pale grey for a Japanese game, a black TurboChip for an American one, its label from
  ScreenScraper taken from the same region as the card.
- SELECT+Y goes round a television's console's picture sizes, and its system keeps the one
  it was left in: integer, its actual size at the largest whole scale; keep aspect, a television's
  4:3 rather than the SNES pixels' 8:7, filling a 640x480 screen; and stretch, over the whole
  screen. A PlayStation game starts in 4:3, as it always has, its picture changing size between
  menus and play. The handhelds' SELECT+Y is still the colour correction.

## omega-zero 1.2.0

Supafaust runs SNES games, a game that takes the console down can no longer trap it at boot, and
labels take a quarter of the room and no longer hold the boot.

- SNES games run on Supafaust. Chosen with X, Supafaust took omega-zero down on a game's first
  frame and left the console on its boot screen: it forgets the defaults of its own options once
  a game has loaded, and read an empty one back. omega-zero now answers every option a core
  declares, with the core's own default where omega-zero sets none, as any libretro frontend does.
- A game whose core takes omega-zero down as it starts is no longer opened again at every boot.
  The next boot leaves it on the shelf, selected, rather than resume it, so the console can no
  longer get stuck on its boot screen over one game. That boot says so after the opening, on its
  terminal: which game went down, on which system and core, and how to try it another way. A, B
  or START goes on to the shelf once its prompt is up.
- When omega-zero goes down, the card keeps what it last said in `crash/omega-zero.log` and its
  whole memory as it went down in `crash/omega-zero.core.gz`, for a debugger. It starts again once
  the core is written, some seconds later. A crash within ten minutes of the last keeps the first
  core, and none is written when it would leave the card less than 512 MB.
- Labels take about a quarter of the room on the card. Once a label is cut to its cart, the
  label itself is shrunk to the smallest size that still covers every face its system draws it
  on, since no face is drawn bigger than that; until now each one was kept 600 pixels wide. Every
  cart looks as it did. Labels already on the card, or copied there by hand, are shrunk once in
  the background after the boot.
- Labels fetches each label at about two thirds of the width it did, so a sync downloads about
  half as much.
- The boot no longer reads any label before the shelf comes up. Every cart starts in its
  generated label and is drawn in its own on threads that stand back from the shelf and the
  game, the carts on screen first, a few a frame, while the opening plays.

## omega-zero 1.1.0

The SNES and the PlayStation join the Game Boys: their games run, and they stand on shelves of
their own, SNES carts and PlayStation discs modelled like the Game Boy carts.

- SNES games go in `Games/SNES` (`.sfc`, `.smc`). A game from the USA stands as the American SNES
  cart; one from Japan, Europe or anywhere else stands as the Super Famicom cart, as it was sold.
  The region comes from the ROM's header, a tag in the file name such as `(USA)` or `(Japan)`
  wins over it, and `cart_shell.ini` can set a cart's shape to `ntsc` or `sfc`.
- Two SNES cores, Snes9x and Supafaust, chosen per cart with X, as for the GBA's two. Snes9x is
  the default.
- PlayStation games go in `Games/PS1` as `.cue` with their `.bin`, `.chd`, `.pbp` or `.m3u`, also
  one folder down. They run on PCSX ReARMed, which carries its own BIOS; a real one in `BIOS/` is
  used when it is there.
- A PlayStation game stands on its shelf as its disc. A game on several discs is one entry, its
  discs stacked one behind another with a gap between them, and the whole stack goes down into
  the handheld. Files named `(Disc 1)`, `(Disc 2)` and so on are put together as one game, with
  a playlist made for them under `Config/playlists/PS1/`. In a game, SELECT+MENU opens DISC to
  put another disc in, and the disc in the drive is the one there when the game is resumed.
- In a SNES or PlayStation game, X, Y, L1 and R1 go to the game. A PlayStation game takes L2 and
  R2 too: fast-forward is SELECT+R2 held, and it has no rewind. The SNES keeps L2 rewind and R2
  fast-forward.
- The SNES picture is drawn at twice its size; the PlayStation's fills the screen at 4:3. A
  game made for 50 Hz runs at 50 Hz.
- Labels fetches SNES labels, and the label of each PlayStation disc.
- Snes9x is free for non-commercial use only; Supafaust and PCSX ReARMed are GPL-2.0. Their
  licences and source are in `System/licenses/`.

## omega-zero 1.0.1

The boot no longer waits on the labels: each one is cut to its cart once, as it is fetched.

- A card with hundreds of labels boots as quickly as one with none. Each label is cut to its
  cart's face once, right after Labels fetches it, and kept in `Labels/<system>/.cut/`; a boot
  draws the carts from those small cuts, on every core. Until now each boot decoded every
  full-size label before its first frame, and with a few hundred of them the boot logo stayed up
  long enough to look frozen. Labels already on the card, or copied there by hand, are cut once
  in the background after the boot, the carts on screen first, and wear a generated label until
  then.

## omega-zero 1.0.0

Labels fetch in the build you download: omega-zero now has its own ScreenScraper key.

- Labels, in Settings, fetches the scanned label of every cart that has none in the release
  build too. Until now a release carried no ScreenScraper developer key, so the screen said it
  could not reach ScreenScraper. You still sign in with your own ScreenScraper account.

## omega-zero 0.0.4

The slot under the shelf is gone: carts go down into the handheld, and the game comes on like a
tube TV.

- The slot under the shelf is gone: a cart goes into the handheld itself. From the middle of the
  shelf it rises a little, then is pulled down out of the bottom of the screen, and the game
  comes on as a tube TV does: a dot, a line across, then the picture opening white and fading to
  its colours. Leaving a game plays it backwards, and a cart the core turns away goes back out
  the same way under its warning sign.
- The carts stand in the middle between the top bar and the bottom bar, at their usual sizes. A
  Game Boy cart no longer grows on its way in.
- The shelf's system, GBA, GB or GBC, is in a pill between the bottom bar's buttons, always. It
  rises in as L1 or R1 changes shelf, and a letter jumped to with Up or Down shows in it for two
  seconds.
- Config/theme.txt's `recess` and `opening` coloured only the slot and are no longer read.

## omega-zero 0.0.3

Settings in the style of Mega Man Zero's menus, with Network, Bluetooth, Theme and a POWER menu;
every screen drawn in the UI kit's 8/16-bit pixel art; carts as low-poly models drawn the way a
PlayStation drew 3D; and an opening after Mega Man X5's boot terminal at power-on.

- Everything around the shelf is on the menus' 2-pixel grid: the slot's edges and its scoop, the
  slot's name in the menus' type and the theme's dim colour, the top bar's clock, figure and
  "ssh" (drawn bold the kit's way), and a generated label's title, now always Pixel Code at its
  own size. A cart the core turns away comes out under a pixel-art warning sign in the theme's
  colour. The background drifts two pixels at a time, a refused cart shakes a whole pixel at a
  time, and the boot screen fades out in four steps.
- The save states, MENU ×2 in a game, are drawn in the menus' pixel art. The shelf's top bar
  stands over the screenshot in place of a dark strip of their own; a SAVE STATES panel at the
  top in the middle says how long ago the save shown was made, with a dot for each save under
  it, the one shown lit; and the bar along the bottom has B RETURN and A LOAD. Nothing over the
  screenshot is see-through any more.
- Save states only save and load: Y no longer deletes the save shown, and X no longer undoes the
  last save or load.
- `<omega-hints>` joins the UI kit: a screen's keys on one line of the kit, on a ground of their
  own, for where the bar's hints would sit on a picture.
- The link screen (SELECT + MENU in a game) is drawn in the menus' kit: the theme's backdrop, a
  LINK panel with ROLE (HOST or JOIN, Left and Right swap it) and MODE (CABLE or WIRELESS,
  SELECT switches it where the game can), what is happening as a note under them, and the
  bottom bar with RETURN and LINK, SELECT MODE and ◀▶ SWAP between them. The plug, its cable,
  the port, the wireless adapter, its radio arcs and the clicks of a plug going home are pixel
  art on the 2-pixel grid, the plug still the purple of the real cable. A link that fails lifts
  the plug out and shakes it a pixel either way instead of tilting it, and the arcs pulse in four
  steps.
- The carts are low-poly models drawn the way a PlayStation drew 3D: a face and a side for
  every cut of the outline, each lit on its own, corners that land on the 2-pixel grid as they
  turn, textures mapped without perspective, and colour in 15 bits through the PlayStation's
  dither. The one you are on sways twenty degrees either way, seen from closer than before, so
  its side and the step under a GBA cart's grip show. The cart going into the slot and the core
  picker's lid are the same model. A cart is one draw instead of up to seventeen.
- The volume, brightness, blue light and rewind show as a gauge drawn like the menus: the
  level's name in a tab, then a cell for each step, lit as far as the level reaches, and its
  icon, on the 2-pixel grid in the colours of Settings > Theme, with no dark band behind it. It
  stands at the top of the screen, on the shelf just under the top bar, and fades out in four
  steps. What just happened shows the same way, a small panel titled SAVE STATE, LINK or COLOUR
  over "State saved", "Link ended", "Correction on" and the rest.
- Fast forward's badge in the corner is a key cap holding ▶▶ and the speed, ×2 to ×6, lit
  while it is latched. A link's badge shows a link, lit while hosting and dark when joined, and
  broken once the other handheld is lost.
- The core picker is pixel art on the 2-pixel grid: the open cart in its own plastic, the board,
  the ROM chip marked with the game's title, the sockets and the chip, with outlines and flat
  colours. The title and the cores' names are in Pixel Code at its own size and spacing. The
  chip hops between the sockets a pixel at a time, level, and the shadows under it and under
  the lid are checker dither.
- About is a window like Settings, drawn in the menus' kit in place of the sticker. OMEGA-ZERO
  lists the version, the build (its commit, with -DIRTY after it for a build with changes not
  committed), the author, @oauramos, the handheld as BaseOS names it, and how full its
  battery is and whether it is charging. CREDITS under it says what omega-zero is made with and
  on, a line each. The barcode, the ANBERNIC wordmark and the made-up rating lines are gone.
- A bar along the bottom of the shelf: SELECT CONTROLS on the left, START SETTINGS on the
  right. The slot sits a bar higher to make room for it.
- Game Boy carts stand at 80% of their size on the shelf and grow to full size as they go into
  the slot.
- The handheld starts on an old PC's BIOS screen, after Award's, in place of the logo: the
  OmegaZero BIOS, "An Anbernic Ally", oauramos Software Inc., the H700, a memory test, BaseOS's
  Plug and Play Extension and Press START to enter SETTINGS, with the OmegaZero logo in 16
  colours where Award put its Energy Star. It is set in the opening's letters, where its
  terminal prints. `task bootlogos` renders it; `task bootlogos:logo` renders the old logo.
- An opening after Mega Man X5's NOM ENGINEER WORK SYSTEM boot screen, told about the handheld
  it runs on. omega-zero's first frames show the boot screen where the handheld drew it, and it
  fades to black. Then a terminal fades in, in X5's wide mint letters and its beeps: the model,
  the memory counted up, the H700, the Mali-G31, the battery and its charge, a login as root,
  `>omega -boot -a` typed out and three files read. After ten seconds it fades out and the shelf
  fades in. Any button cuts it short, and that press does nothing on the shelf. Once the
  shelf shows through, a press ends the opening at once and works as usual. POWER and the lid
  end it at once. A boot back into a game, or to the clock, cuts as before.
- START on the shelf opens Settings, a window in the style of Mega Man Zero's menus, in place of
  the old quick menu. CONFIGS holds Fast Forward (2X, 3X, 4X or 6X), Fast Forward Sound, Colour
  Correction, Rumble and Labels; GENERAL holds Date & Time, Network, Theme and About.
- A row that Left and Right change shows ◀ ▶ while it is lit. A row that opens a screen ends
  in ›.
- A tap of SELECT on the shelf opens CONTROLS: what every button does, on the shelf and in a
  game, on one panel. SELECT held with another button works as before.
- The Wi-Fi screen is now Network, under Settings. Its NETWORK panel switches Wi-Fi, Network
  Time and SSH. AVAILABLE NETWORKS shows each network's signal, a padlock on those with a
  passphrase, and CONNECTED, JOINING or SAVED. Y forgets a saved network.
- Network looks for networks only when X is pressed, once each time, and the bar says X SCAN.
  Until then it lists the network joined and the saved ones, with a note to press X. It no
  longer scans every 12 seconds while it is open, which cost battery and, on the RG35XX SP,
  came before reboots that sometimes hung.
- Wi-Fi, Network Time and SSH are each ON or OFF, and Y on any of them opens its panel. Wi-Fi's
  shows the network joined, its signal, the handheld's address, `<name>.local` and the radio's
  MAC address. Network Time's shows whether a time server has set the clock, and the date, time
  and zone. SSH's shows how to log in from a computer: the address, `<name>.local`, user `root`,
  the password and port 22. SFTP uses the same login.
- SSH ON starts the SSH server and OFF stops it, leaving a login already made to carry on; the
  card remembers which.
- The first time omega-zero runs on a card whose `baseos.conf` sets no `ssh_password`, it gives
  root a password of six random digits, at once and in `baseos.conf`, so BaseOS keeps it. A
  password you set there yourself is kept.
- Cart Labels is no longer on the Wi-Fi screen: it is Labels, in Settings.
- Theme, Date & Time and Labels are panels over the background, and the passphrase
  keyboard is a window.
- In the menus the bottom bar says B RETURN and A CONFIRM. A screen's own keys sit in the middle
  of it: Y INFO and Y FORGET on Network, START FETCH and Y SIGN OUT on Labels. Between its two
  ends there is nothing but those keys, over the background.
- Every move between screens slides, over a background that keeps moving. Going into a screen,
  the one you leave goes out to the right and the new one comes in from the left; coming back is
  the mirror. Leaving the shelf, the top bar goes up, the carts sideways and the slot down.
  Settings, from the shelf, slides the other way round: the carts go out to the left as it comes
  in from the right, and it goes back out to the right. Inside Settings every screen slides the
  usual way.
- The menus, both bars and the slot take their colours from Settings > Theme > Colour.
  Night is grey; Amber is Mega Man Zero's own colours.
- Theme is what Background was: the background's pattern, its motion and its colour. It also
  picks the font of the bottom bar's big words, Bold or Thin.
- Restart no longer freezes the console after Settings > Network has been open. The RTL8821CS's
  Wi-Fi driver hung the kernel's shutdown when it had just gone into its power saving, as it does
  after scanning for networks, so the console stayed frozen until it was reset. omega-zero now
  lets go of the driver itself before a restart or power off: wpa_supplicant and the DHCP client
  stop, the interfaces go down, and the device is unbound from its driver.
- The top bar lights Wi-Fi and ssh within a second of a network being joined, and puts them out
  as quickly when it is lost. After boot they stayed dark until a menu was opened.
- Bluetooth, under Network in Settings, on handhelds that have it. Its screen switches it on and
  off and, while it is on, lists the devices paired, then those a look finds. A pairs with a new
  device and connects it, connects a paired one, or disconnects one connected; Y forgets a
  paired one. Settings names the device connected. The card remembers whether Bluetooth is on,
  bringing it up at boot, and the top bar lights its icon while it is. Pairing asks nothing on
  screen, which most gamepads and headphones take. Game sound over Bluetooth headphones and
  Bluetooth gamepads as controllers are still to come.
- The Bluetooth screen looks for devices only when asked: it opens on the paired devices and
  "Press X to look for devices.", and X SCAN looks for 12 seconds, saying "Looking for devices…"
  while the devices it finds join the list, which keeps them until the screen is left. Devices
  are listed by name: one found that gives none, most often a beacon nobody can pair with, is
  left out rather than shown by its address.
- Holding POWER opens POWER, a panel like the other menus over the background, with RESTART and
  POWER OFF and B RETURN and A CONFIRM on the bar; B goes back to where you were, a game
  included. It comes down from the top as the screen under it drops away, and goes back up. After
  a choice, in place of the black screen, a RESTART or POWER OFF panel comes down the same way and
  says "Restarting…" or "Turning off…" until the handheld goes down, and the bar sinks away.

### For developers

- `assets/ui/flow.html` walks every new screen with the slides the device draws, and is the
  reference they are built to. Keys stand in for the buttons, slow motion runs the slides five
  times slower, and the URL's hash picks the screen, colour, panel size and any moment of a
  slide: `flow.html#screen=network&from=settings&t=0.5&colour=amber&shot=1`.
- The storybook has three new components: `<omega-row>`, `<omega-list-row>` and `<omega-bar>`.
- And four for pages, which the site is now drawn with: `<omega-button>`, `<omega-screen>`, `<omega-card>`, `<omega-code>`.
- The kit is in Rust too, in `crates/omega-ui/src/kit/` (palette, pixel, modal, panel, action,
  row, list_row, bar, text, layout). `tests/suite/kit/` holds it to Chrome's screenshots of the
  HTML kit pixel for pixel; `make-refs.sh` takes them again.
- Each menu screen's input and drawing is a file of its own in `crates/omega-zero/src/screens/`,
  its faces are made in `frontend/sync_*.rs`, and `nav.rs` slides between them.
- `card/System/bluetooth.sh` drives the radio for omega-zero (up, down, status, scan on or off,
  pair, connect, disconnect, forget) and prints each device as a tab-separated line;
  `card/test-bluetooth.sh` tests it against fakes of BlueZ's tools.
- The daemons wifi.sh and bluetooth.sh leave running, and a dropbear omega-zero starts again,
  no longer hold the framebuffer open or share omega-zero's session and signals.
- Now that root's password is random, `task deploy:wifi` and `task log:wifi` log in with
  `CONSOLE_PASSWORD` or, without it, the first line of a git-ignored `.console-password` at the
  top of the repo.

## omega-zero 0.0.2

- A cart leaning half off the screen is drawn whole on every GPU: some drivers dropped it for a
  frame. Turning carts go through a shader of their own and everything else through the one it
  always had, so the shelf costs no more to draw than before carts turned.

### For developers

- `task deploy:wifi` builds omega-zero, copies it onto a console on the home network over SSH
  and reboots into it; `task log:wifi` prints its log. `PROFILE=device-dev` builds in seconds.
- Each crate's tests build as one binary, and the suite runs in about 42 s instead of 130 s.

## omega-zero 0.0.1

The first release, for the RG35XX SP and the other H700 handhelds BaseOS runs on.

### Every panel, natively

- omega-zero lays itself out for the panel it finds, from the model BaseOS names: 640x480 on
  the RG35XX SP instead of the RG SP's 720x480 picture shrunk to fit.
- On a 640x480 panel, GBA games fill the width (640x427) through a sharp scaler, over the
  console's body carrying the GAME BOY ADVANCE logo. Game Boy games stay at 3x through the LCD
  mask.
- Your own overlays: a `.png` the size of the screen in `Overlays/GBA`, `Overlays/GB` or
  `Overlays/GBC`, laid over the game. One that would cover the game is ignored. Name one
  `640x480-actual.png`, `640x480-aspect.png` or `640x480-stretch.png` for one picture size
  only; `640x480.png` serves every size without one of its own.
- The boot logo is only ever replaced with one the size of the device's own. Logos ship for
  640x480, 720x480 and 720x720 panels.
- Rumble works on devices whose motor is the PMIC's `moto` pin rather than a force feedback
  node.
- Hosting a link works on devices whose Wi-Fi driver gives no second interface.
- A panel mounted on its side is turned in software (the RG28XX).
- `System/probe.sh` writes a hardware report, also from an empty `RUN_PROBE` file at boot, for
  device reports.

### Wi-Fi, SSH and labels

- Wi-Fi in the quick menu: switch it on, pick a network and type its passphrase on an
  on-screen keyboard. Networks are remembered in `Config/wifi.conf` and joined again at boot.
- Once joined, the Wi-Fi screen shows the address and name to reach the handheld over SSH and
  SFTP.
- Network Time keeps the clock right through BaseOS whenever Wi-Fi is joined.
- A link takes the radio over from home Wi-Fi and gives it back when it ends.
- Handhelds without Wi-Fi don't show the row.
- Cart Labels, on the Wi-Fi screen: sign in with your ScreenScraper account and fetch the
  scanned label of every cart that has none, from the ROM's own region first. Labels go on the
  shelf as they arrive. Yours are never replaced.

### A new look

- Every word on screen is in Pixel Code, a pixel font set on its own grid so it stays sharp.
- A top bar over the shelf: Wi-Fi, Bluetooth and ssh on the left, lit while they are up; the
  clock in the middle; the battery on the right.
- The shelf's background is yours to pick under START > Background: a grid, raised plates
  (riveted or not), dotted lines, a dithered grid, bits or a plain colour, drifting or still, in
  eight colours, every pattern in the same 2x2 pixels as the words over it. A wallpaper on the
  card still works.
- The slot below the shelf is bigger: a cart slides into it at full size instead of shrinking.
- The quick menu scrolls when its rows outgrow the screen.
- On the shelf START opens the quick menu and X the core picker; MENU opens nothing there.
- The carts on the shelf are solid. The one you are on floats and sways ten degrees either way,
  showing its edge, and every cart leans into a scroll. It squares up as it slides into the
  slot or opens for the core picker.
- The boot logo is the OMEGA ZERO title in pixel art, edged in white, over the shelf's grid.
  Its source is `assets/logo/omega-zero-logo.html`; `task bootlogos` renders it for every
  panel, and `STYLE=smooth` renders the drawn-straight version instead.
