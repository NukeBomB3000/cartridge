<h1 align="center"><img src="assets/logo/cartridge-boot-logo@2x.png" width="520" alt="Cartridge"></h1>

<p align="center"><b>A shelf of real-looking cartridges, discs, tapes, prints and books for Anbernic H700 handhelds and the GKD 350H Ultra.</b><br>
Pick a game off the shelf, pull it down into the handheld and play: GBA, GBC, GB, Game Gear, NES,
SNES, Master System, Mega Drive, PC Engine, PlayStation, Nintendo DS and PSP. The same shelf holds
your music as cassettes, your films as VHS tapes, your pictures as Polaroids and your books as
books, on <a href="https://github.com/pvaibhav/BaseOS">BaseOS</a>.</p>

<p align="center">
<a href="https://github.com/NukeBomB3000/cartridge/releases"><b>Download</b></a> ·
<a href="CHANGELOG.md"><b>Changelog</b></a> ·
<a href="https://oauramos.github.io/omega-zero/"><b>Upstream site</b></a> ·
<a href="https://github.com/oauramos/omega-zero/wiki"><b>Upstream wiki</b></a>
</p>

<p align="center">
<img src="screenshots/shelf-gba.png" width="250" alt="The Game Boy Advance shelf: carts with their label scans, the one in the middle floating">
<img src="screenshots/shelf-snes.png" width="250" alt="The Super Nintendo shelf: SNES carts with their labels">
<img src="screenshots/nds-shelf.png" width="250" alt="The Nintendo DS shelf: DS cards with their labels">
</p>

## Why Cartridge

Most custom firmware gives you a list of file names. Cartridge gives you a shelf of the games
themselves, each modelled after the real thing, with its own label scan, and then gets out of the
way: one button to play, one to resume, nothing to set up first.

- **It looks and feels like a collection.** Every system has its own carts or discs in their real
  shapes and plastics, drawn the way a PlayStation drew 3D, with the label scanned for each game.
  The one you are on floats, sways and does tricks; the back is modelled too. Seventeen colour
  themes, backgrounds after real handhelds, and a CRT shader that follows each console's lines.
- **The right emulator for every system, one tap away.** Gambatte for the Game Boys (it takes
  40 to 56 % less CPU than mGBA, which is battery), DSperate for the Nintendo DS, PCSX ReARMed or
  SwanStation for the PlayStation, mGBA or gpSP for the GBA, and more. A tap of SELECT opens the
  cart over a drawing of the console's mainboard: the core and the system's settings in one place.
- **Everything is in the box.** RetroAchievements (softcore), a game menu with the game's guide,
  its achievements and the settings, a five-band equalizer, save states with a switcher, rewind,
  fast-forward, link play between two handhelds, Wi-Fi, Bluetooth and SSH, all without leaving
  the shelf.
- **More than games.** Music, films, pictures and ebooks have shelves of their own, with the same
  navigation: the folders of `Music/` are cassettes, `Videos/` VHS tapes, `Pictures/` Polaroids and
  the EPUBs of `Books/` hardbacks. Each has its own player, and each remembers where you were.
- **A television, too.** Plug an HDMI cable into an RG40XX, an RG CubeXX or an RG SP and the
  handheld switches over, no reboot: the picture is sharp at twice its size on a 1080p signal,
  and unplugging brings the screen back. The RG40XX's analog sticks are real sticks in a
  PlayStation game, and their lights can follow the theme.
- **Easy on the battery and the card.** Each system gets the CPU clock it needs, the handheld
  sleeps by itself and powers off a few minutes later, and the autosave spares the card.
- **Picks up where you left it.** It resumes the last game at boot, or opens the shelf on the cart
  you last looked at.
- **One build for the H700 family.** It reads the model from BaseOS at boot and lays itself out
  for its panel, from 640x480 to the square RG CubeXX, with the panel at 120 Hz where it can. The
  same build runs on the GKD 350H Ultra (RK3576) under BasedOS.
- **Open source** under the GPL, installed by copying a folder to a card.

Cartridge is a fork of [omega-zero](https://github.com/oauramos/omega-zero), itself a fork of
[slot](https://github.com/BrandonKowalski/slot). It keeps omega-zero's shelf, screens and cores and
adds a Nintendo DS emulator, more cores to choose from, a lot of looks to change and a few things
slot's other fork, [slot-fragile](https://github.com/fragilesilver/slot-fragile), did first. The
crates, the binary and the settings file carry the new name; an old `omega-zero.state` is moved
over on first boot.

## What it adds to omega-zero

<p align="center">
<img src="screenshots/nds-shelf.png" width="380" alt="The Nintendo DS shelf: a DS card, the one in the middle floating">
<img src="screenshots/nds-game.png" width="380" alt="Mario Kart DS running, both screens in one picture, the top one large">
<br><sub>Nintendo DS: its own card model on the shelf, and both screens in one picture</sub>
</p>

- **Nintendo DS** from `Games/NDS`, on [DSperate](https://github.com/beebono/DSperate) built from
  source with an automatic frameskip. Both screens share one picture with the top one large; R2
  fast-forwards and L2 swaps the screens, and there is no stylus. SELECT+MENU opens a pause menu
  after DSperate's own, with save and load state, the save states, a short list of options,
  resume and quit.
- **PSP** from `Games/PSP` (`.iso`, `.cso`, `.pbp`), run by [PPSSPP](https://www.ppsspp.org/), a
  program of its own that takes the screen: A on a UMD seats it, the frontend steps aside, and
  holding MENU leaves it (a tap opens PPSSPP's pause menu) and brings the shelf back at the same
  UMD. The game is saved as it is left, loaded as it is come back to, saved when the power button
  is held or the battery runs out, and started again by the next power-on; RetroAchievements
  work, softcore. The volume keys move the volume and show the same gauge as everywhere else. PPSSPP is GPL and
  is not part of this repository: `scripts/build-psp.sh` builds the SDL it needs and puts it,
  PPSSPP from the PSP pak for NextUI and a tool that maps the buttons into `System/psp/` of the
  card. Its saves and save states are the card's `Saves/PSP` and `States/PSP`.
- **A system's settings, on a board of its own.** A tap of SELECT on the shelf opens the cart over
  a drawing of the console's mainboard: a Game Boy board (DMG-BEAN-02's look) to pick between
  Gambatte and mGBA, PlayStation's PU-18 to pick between PCSX ReARMed and SwanStation. Under the
  board stand the system's other settings (picture, look, colour, ghosting, palette,
  performance); Up and Down move between the board and them. All of it holds for every game of the
  system.

<p align="center">
<img src="screenshots/gb-core-board.png" width="380" alt="The core picker on a Game Boy board, Gambatte and mGBA as its chips">
<img src="screenshots/ps1-core-board.png" width="380" alt="The core picker on the PlayStation's PU-18 board, PCSX and SwanStation as its chips">
<br><sub>Core pickers: Game Boy and PlayStation</sub>
</p>

- **Gambatte** runs the Game Boy and Game Boy Color games, built from source: on the RG SP it takes
  40 to 56 % less CPU than mGBA for the same game, which is battery. A Game Boy-only game runs as on
  the original, where SELECT+L2/R2 changes its palette; mGBA stays one press away, and link play
  asks for it.
- **SwanStation** (the libretro DuckStation) for the PlayStation, drawing in software at the
  PlayStation's own size on a thread of its own: on the RG SP that is more than twice as fast as
  the GPU renderer was, so it has none: it always draws in software. PCSX ReARMed stays the default.

<p align="center">
<img src="screenshots/gambatte-palette.png" width="380" alt="A Game Boy game in Gambatte's palette GB Pocket">
<img src="screenshots/gb-palettes.png" width="380" alt="Three Game Boy palettes side by side: the original green, GB Pocket and GB Light">
<br><sub>Game Boy palettes on SELECT+L2/R2</sub>
</p>

- **Cart colours.** Y on the shelf paints the cart: twelve pigments, among them Ruby Red,
  Sapphire Blue, Emerald Green and Atomic Purple, in solid, clear or glittered plastic, kept per
  game.
- **Looks to change:** seventeen theme colours, backgrounds after real handhelds (Game Boy, DS,
  3DS, PSP and Switch), a text logo and a boot logo of a GBA cart, a CRT shader that follows each
  console's lines, ghosting for the television's consoles, and finer brightness steps whose
  lowest is the dimmest picture you can still see.
- **A five-band equalizer** in Settings, with a test sound, for the handhelds' small speakers.
- **The in-game menu has three tabs**, Guide, Achievements and Settings, in the theme's colours: the
  game's guide, its achievements with points and what is still locked, and a list for brightness,
  volume, screen look, palette and the running core's own options.
- **RetroAchievements**, softcore: sign in under Settings > Achievements and the game in the core is
  followed for unlocks, which pop up over it in the theme's colours. Saves, states, rewind and
  fast forward all stay on; there is no hardcore mode.
- **Sleep and power off by themselves:** after ten idle minutes the handheld sleeps, any button wakes
  it; three minutes into any sleep, lid shut included, it powers off. Both times are set in
  Settings > Sleep.
- **Battery and card:** each system gets the CPU clock it needs, and the autosave writes a game's
  save every minute but its resume state every five, so the card is spared.

<p align="center">
<img src="screenshots/cart-colour-glitter.png" width="380" alt="A Game Boy Advance cart in glittered Ruby Red, with the CART panel's COLOUR and FINISH rows under it">
<img src="screenshots/equalizer.png" width="380" alt="The equalizer: five bands from 150 Hz to 6 kHz with a preset row">
<br><sub>Cart colours, and the equalizer</sub>
</p>

<p align="center">
<img src="screenshots/shelf-nes.png" width="380" alt="The NES shelf in the blue theme">
<img src="screenshots/game-guide.png" width="380" alt="A game guide open over a paused game, in the theme's colours">
<br><sub>A shelf in the blue theme, and a game guide</sub>
</p>

<p align="center">
<img src="screenshots/game-menu-achievements.png" width="380" alt="The game menu's Achievements tab">
<img src="screenshots/game-menu-settings.png" width="380" alt="The game menu's Settings tab, with the handheld's settings and the core's options">
<br><sub>The game menu's Achievements and Settings tabs</sub>
</p>

<p align="center">
<img src="screenshots/label-without-artwork.png" width="380" alt="A Game Boy cart with no label scan: its title set big on a lit label with a frame">
<img src="screenshots/cart-twirl.png" width="380" alt="The cart in the middle halfway through a twirl">
<br><sub>A label made for a game with no artwork, and a cart doing one of its tricks</sub>
</p>

<p align="center">
<img src="screenshots/cart-back-gb.png" width="250" alt="The back of a Game Boy pak: a recess with small print and a screw well">
<img src="screenshots/cart-back-snes.png" width="250" alt="The back of a SNES cart">
<img src="screenshots/cart-back-nds.png" width="250" alt="The back of a Nintendo DS card">
<br><img src="screenshots/cart-back-nes.png" width="250" alt="The back of an NES Game Pak">
<img src="screenshots/cart-back-pce.png" width="250" alt="The back of a HuCard">
<img src="screenshots/disc-back-ps1.png" width="250" alt="A PlayStation disc turned over to its silver side">
<br><sub>Every cart and disc has a back, moulded the way its shell is</sub>
</p>

<p align="center">
<img src="screenshots/shelf-gba.png" width="250" alt="The Game Boy Advance shelf">
<img src="screenshots/shelf-gb.png" width="250" alt="The Game Boy shelf">
<img src="screenshots/shelf-snes.png" width="250" alt="The Super Nintendo shelf">
<br><img src="screenshots/shelf-ps1.png" width="250" alt="The PlayStation shelf: discs, a game of two discs as a stack">
<img src="screenshots/shelf-pce.png" width="250" alt="The PC Engine shelf">
<img src="screenshots/shelf-md.png" width="250" alt="The Mega Drive shelf">
<br><img src="screenshots/shelf-psp.png" width="250" alt="The PSP shelf: UMDs in their pale shells, each with its mini disc in the round window">
<br><sub>A shelf for each system</sub>
</p>

<p align="center">
<img src="screenshots/cheevos-settings.png" width="380" alt="Settings, Achievements: the signed-in account and its switches">
<img src="screenshots/cheevos-notice.png" width="380" alt="An achievement notice over a running game">
<br><sub>RetroAchievements: the account, and a notice when one is earned</sub>
</p>

<p align="center">
<img src="screenshots/nds-pause-menu.png" width="380" alt="The Nintendo DS pause menu over a running game">
<img src="screenshots/shelf-remembered.png" width="380" alt="The shelf opened on the cart last browsed">
<br><sub>The DS pause menu, and the shelf that opens where it was left</sub>
</p>

## Music, video, pictures and books

The shelf goes on past the games. Each kind has a shelf after the Nintendo DS's, with one model
for what it holds, and each opens its own player. Folders work the same everywhere: A on a tape
whose folder has folders in it goes in, B comes out, and a folder with only the kind's files in it
is something to play. A short A goes on from where you were, a long A (as for a game) starts again,
and holding MENU leaves a player as it ejects a game.

<p align="center">
<img src="screenshots/music-tape-shelf.png" width="380" alt="The Music shelf: a compact cassette in black plastic, its folder's name on the white strip, the two hubs cut right through the shell">
<img src="screenshots/music-tape-album.png" width="380" alt="Albums of an artist as cassettes, each with a colour band of its own">
<br><sub>Music: every folder is a cassette. The hubs and the holes in its foot are real holes, and Y paints it like a cart</sub>
</p>

<p align="center">
<img src="screenshots/music-player.png" width="380" alt="NOW PLAYING: the song, its place in the album, the time and the state">
<img src="screenshots/video-vhs-shelf.png" width="380" alt="The Video shelf: VHS tapes with the film's name on the black label and a roll of tape on each reel">
<br><sub>The music player (MP3, FLAC, OGG, WAV, AAC, M4A), and the Video shelf</sub>
</p>

- **Music** is decoded with [Symphonia](https://github.com/pdeljanov/Symphonia) and fed to the same
  audio ring as the games, so the equalizer works on it. A pauses, Left and Right jump ten seconds,
  L1 and R1 skip a song. The player keeps the handheld awake like a game, dims the screen after
  30 seconds and puts the stick lights out.
- **Video** is a VHS tape for each film, with a roll of tape on each reel, thick on one side and
  thin on the other as its name says. A film plays through `System/ffmpeg`, FFmpeg built from its
  own source (LGPL, `scripts/build-ffmpeg.sh` checks its signature): a 1080p H.264 video decodes at
  twice its own speed on an RG40XX and uses under half of its cores. The sound is the clock, so
  the picture never drifts. Left and Right jump ten seconds, Up and Down a minute, X picks the next
  sound track, SELECT+Y fits or stretches the picture.

<p align="center">
<img src="screenshots/pictures-polaroid.png" width="380" alt="The Pictures shelf: a Polaroid wearing the first picture of its folder, the folder's name written on its chin">
<br><sub>The Pictures shelf</sub>
</p>

- **Pictures** stand as Polaroids wearing the first picture of their folder. The viewer shows them
  fitted to the screen (SELECT+Y stretches), Left and Right turn to the next, A shows the name
  and nothing else is ever laid over a picture. JPEGs are decoded no bigger than the screen needs
  and turned upright by their Exif data, PNGs too.

- **Books** (`.epub` and `.txt`) stand as hardbacks with their own cover, a round spine on the
  left and a page block set back from the boards. The reader sets the text in whole lines, with
  L2 and R2 for the text size (eight sizes, kept), Up and Down for a line, L1 and R1 for a page.
  SELECT+Y switches a dark page on and off, and SELECT+X turns the screen a quarter, clockwise,
  back, or upright, to read in portrait: the d-pad turns with it.

Put the files in `Music/`, `Videos/`, `Pictures/` and `Books/` on the card, in as many folders as you
like. A book's cover is cut from its EPUB and kept in `Labels/Books/.covers/`; a `Labels/Books/<name>.png`
of your own takes its place.

## Apps

The Apps shelf, always there, holds the handheld's own programs as 3.5" diskettes, each in its
own colour with its sign and name on the label:

- **Playtime**: the games played longest first, each with its label as an icon, the time played,
  the system, how often it was started and when it was last played; the total at the top. Time
  counts only while a game runs, not paused or asleep, and is kept in `Config/playtime.ini`.
- **Battery**: the charge drawn over the last 24 hours or 7 days (◀ ▶), times on the charger in
  their own colour and times the handheld was off dashed; under it how fast the charge goes while
  the handheld is on, what it lost the last time it was off, and the busiest things it did. The
  log is `Config/battery.csv`, a line at boot, every five minutes and as it powers off.
- **Files**: DinguxCommander, the file manager, with two panes to copy, move, rename and delete
  between; MENU held leaves it. It is GPL-3.0 and built from its source by
  `scripts/build-files.sh` into `System/commander/` (not kept in this repository), on the SDL
  `scripts/build-psp.sh` puts in `System/psp/`.

<img src="screenshots/apps-shelf.png" width="380" alt="The Apps shelf: Playtime, Battery and Files as 3.5 inch diskettes">
<img src="screenshots/playtime-app.png" width="380" alt="Playtime: the games played, each with its label as an icon">
<img src="screenshots/battery-app.png" width="380" alt="Battery: the charge over the last 24 hours, and the drain on and off">
<img src="screenshots/files-commander.png" width="380" alt="Files: DinguxCommander's two panes on the card">

Every change is in the [changelog](CHANGELOG.md).

## Features

**The shelf**
- A shelf for each system, modelled low-poly with real label scans: Game Boy carts in their own
  plastics, NES carts as the grey Game Pak or a Famicom cart in its game's own colour, SNES carts
  in the American shape for a game from the USA and the Super Famicom's for the rest, Mega Drive
  carts or the American Genesis's, black Game Gear and Master System carts, PC Engine HuCards,
  pale grey or an American black TurboChip, Nintendo DS cards, and PlayStation discs, a game on
  several discs standing as a stack of them.
- The cart you are on floats and sways, and every few seconds does a trick: a twirl, two hops, a
  shake, a look aside, a cartwheel. A cart with no label scan gets a label made for it, with its
  title set as big as it will go. A pulls it down out of the screen into the handheld, and the
  game comes on like a tube TV.
- Y paints the cart in one of twelve pigments, solid, clear or glittered, kept per game.

**Playing**
- Cores: Gambatte (default) and mGBA for the Game Boys; mGBA and gpSP for the GBA, and Snes9x and
  Supafaust for the SNES, chosen per system; DSperate for the DS; FCEUmm for the NES; Genesis Plus
  GX for the Mega Drive, with A, B and C on Y, B and A, and for the Game Gear and the Master
  System; Beetle PCE Fast for the PC Engine; PCSX ReARMed (default) or SwanStation for the
  PlayStation, with a BIOS of its own built in.
- GBA fills a 640x480 screen and the PlayStation fills it at 4:3; the NES, SNES, Mega Drive and PC
  Engine are drawn at twice their size, and Game Boy and Game Gear stay at 3x. On every
  television's console SELECT+Y goes round integer, 4:3 and stretched.
- Screen looks on SELECT+X, kept per system: LCD, grid and dot for the Game Boys and the GBA, and
  scanlines, CRT and curved CRT for the television's consoles. The CRT is after
  crt-gdv-mini-ultra's Trinitron look, an aperture grille and a beam that widens on bright parts,
  and stays cheap enough for 60 frames a second at high resolutions.
- A performance overlay on SELECT+START, in a game or on the shelf: frames a second (the core's
  in a game, the frontend's elsewhere), how busy the CPU is and its clock, and the performance
  mode the game plays at. While the card is read-only, SELECT+START repairs it instead.

<p align="center">
<img src="screenshots/perf-overlay.png" width="380" alt="The performance overlay over Alex Kidd in High-Tech World: 60.0 FPS, CPU 19% at 720 MHz, performance Normal">
<br><sub>The performance overlay on SELECT+START</sub>
</p>

- Resume on boot, save states with a switcher, rewind (not on the PlayStation), fast-forward,
  and turbo buttons on the Game Boys and the NES.
- A PlayStation game on several discs is one game: DISC, on SELECT+MENU in a game, puts another
  disc in, and the game resumes with the disc that was in the drive.
- Link play between two handhelds over Wi-Fi, for Game Boy and GBA games: Pokémon trades,
  Advance Wars, Mario Kart and Tetris.

**In the game**
- A short MENU press opens the game menu over the game, in three tabs that L1 and R1 turn between:
  the game's guide (`Guides/<system>/<game>.txt` or `.html`, with paging, scrolling and eight
  text sizes, reopened where it was left), its RetroAchievements, and the settings: what the
  hotkeys change and the options of the core that runs the game.

**The handheld**
- Settings on START, in windows in the style of Mega Man Zero's menus that slide from screen to
  screen, over a background that keeps moving: Equalizer, 5 Games, Rumble, Labels, Achievements,
  Date & Time, Network, Bluetooth, Theme, Sleep and About on one panel.
- Network: home Wi-Fi, network time, and SSH and SFTP, each ON or OFF. Labels are fetched from
  ScreenScraper, one for each disc of a PlayStation game.
- Bluetooth, on handhelds that have it: pair a device and connect it, or forget it. Game sound and
  gamepads work too, each with its own player (1, 2 or automatic) and Nintendo or Xbox button
  layout, kept for the next time it connects.
- Music, video, pictures and books on shelves of their own, each with its player: see
  [Music, video, pictures and books](#music-video-pictures-and-books) above.
- HDMI out on the handhelds with a mini HDMI port: with a cable in as Cartridge starts, the output
  switches to the TV at 1080p60, with the picture drawn at half that size and doubled by the
  display engine so the pixels stay sharp; the stretch hotkey fills the whole screen, and the
  sound follows the cable. The cable can go in and out while it runs: Cartridge saves the game and
  starts again on the right output.
- Analog sticks, on the RG40XX and the CubeXX: they steer the menus, and a PlayStation game
  (PCSX ReARMed or SwanStation) gets a DualShock with the real left and right sticks, and L3 and R3.
- Theme: the background's pattern, its motion and its colour, which the menus and both bars take
  (Night is grey, Amber is Mega Man Zero's own), the bottom bar's font, Bold or Thin, and, on the
  RG40XX and the CubeXX, how the stick lights glow: off, in the theme's colour following the
  display's brightness, or in a colour and brightness of their own.
- On the RG SP, RG34XX SP and RG34XX, the panel runs at 120 Hz and its colours are calibrated.
- A pixel font, a top bar with the radios, the trophy, the clock and the battery, and a bottom bar
  with the buttons.

## Screens

<p align="center">
<a href="https://oauramos.github.io/omega-zero/"><img src="site/media/loops/lid.webp" width="640" alt="An RG35XX SP drawn in 3D, its lid open on the shelf of carts, Emerald in the middle"></a>
<br><sub>The RG35XX SP in 3D, drawn the way a PlayStation drew it, with Cartridge's own screens on it: the loops play on the <a href="https://oauramos.github.io/omega-zero/">site</a></sub>
</p>

<p align="center">
<img src="screenshots/settings.png" width="380" alt="Settings: five categories, Sound, Connections, Look, Games and Media and System"> <img src="screenshots/settings-connections.png" width="380" alt="A category opens its page: Connections holds Network and Bluetooth">
<img src="screenshots/sleep-settings.png" width="380" alt="Settings, Sleep: the idle time before the handheld sleeps and the time before it powers off">
<br><sub>Settings on one panel, and Sleep</sub>
</p>

<p align="center">
<img src="screenshots/crt-md-plain.png" width="250" alt="A Mega Drive game as it is drawn without a screen look">
<img src="screenshots/crt-md-scanlines.png" width="250" alt="The same game with scanlines">
<img src="screenshots/crt-md.png" width="250" alt="The same game in the CRT look: curved edges, a vignette and the glow of phosphor">
<br><sub>SELECT+X goes round the screen looks of a television's console: none, scanlines, CRT</sub>
</p>

<p align="center">
<img src="screenshots/theme-stick-lights.png" width="380" alt="Theme with the stick lights on a colour of their own: Stick Lights Colour, Light Colour Purple, Light Brightness 50 percent">
<br><sub>Theme on an RG40XX: the stick lights, off, in the theme's colour or in a colour and brightness of their own</sub>
</p>

<p align="center">
<img src="site/media/network.png" width="380" alt="Network: Wi-Fi, Network Time and SSH on, and the networks around with their padlocks, signal and CONNECTED">
<img src="site/media/bluetooth.png" width="380" alt="Bluetooth: the radio on, and a gamepad connected, headphones paired, a keyboard and a smart band">
<br><sub>Network and Bluetooth</sub>
</p>

<p align="center">
<img src="site/media/theme.png" width="380" alt="Theme: Background Plates, Motion Moving, Colour Night and Font Bold, over the plates pattern">
<br><sub>Theme</sub>
</p>

## Supported devices

One build runs on all of them: Cartridge reads the model from BaseOS at boot and lays itself out
for its panel. On the H700 handhelds use BaseOS 1.5.4 or later, which fixes waking from deep
sleep.

| Device | Panel | Status |
|---|---|---|
| RG35XX SP | 640x480 | Main target, in daily use |
| RG SP | 720x480 | Tested on hardware, HDMI out included |
| RG34XX SP, RG34XX | 720x480 | RG34XX in use on hardware |
| RG35XX Plus / 2024 | 640x480 | Tested on hardware |
| RG35XX H | 640x480 | Runs on hardware |
| RG35XX Pro | 640x480 | Untested |
| RG40XX V | 640x480 | Tested on hardware: its one stick steers the menus and is an analog stick for a PlayStation game, the screen looks and Wi-Fi work |
| RG40XX H | 640x480 | Tested on hardware: two analog sticks and their lights, HDMI out with sound, and the music, video, picture and book shelves |
| RG CubeXX | 720x720 | Tested on hardware: sticks as d-pad, centred layout |
| RG28XX | 480x640, turned | Tested on hardware |
| GKD 350H Ultra | 1440x1600, turned | Supported, on [BasedOS](https://github.com/thwonp/BasedOS): every system at 60 frames a second, PSP on Vulkan |

Own an untested one? A [device report](https://github.com/oauramos/omega-zero/wiki/Device-Reports)
is the most useful thing you can send.

## Quick start

1. Write the [BaseOS image](https://github.com/pvaibhav/BaseOS/releases/latest) for your model to a
   microSD card (1.5.4 or later), put it in **SD1** and boot once.
2. Copy the contents of the [latest release](https://github.com/NukeBomB3000/cartridge/releases/latest)
   to the root of that card.
3. Put your music, films, pictures and books in `Music/`, `Videos/`, `Pictures/` and `Books/` if
   you have any, and your games in `Games/GBA`, `Games/GB`, `Games/GBC`, `Games/NES`, `Games/SNES`, `Games/MD`,
   `Games/GG`, `Games/SMS`, `Games/PCE`, `Games/PS1` and `Games/NDS` (a `.nds`). An NES game is a `.nes`, a Mega Drive
   game a `.md`, `.gen` or `.bin`, a Game Gear game a `.gg`, a Master System game a `.sms`, a PC
   Engine game a `.pce`. A
   PlayStation game is a `.cue` with its `.bin`, a `.chd`, a `.pbp` or an `.m3u`; a real
   PlayStation BIOS, such as `scph5501.bin`, is used from `BIOS/` when it is there.
   On the GKD 350H Ultra, install [BasedOS](https://github.com/thwonp/BasedOS) instead and copy
   the release to its card the same way.
4. Boot. On the shelf, START opens Settings and a tap of SELECT the system's core and settings;
   SELECT+START shows the frames a second and the CPU.

Two cards and updating are in the site's
[install guide](https://oauramos.github.io/omega-zero/#install); controls and everything else are
in the [wiki](https://github.com/oauramos/omega-zero/wiki).

## Credits and licence

Cartridge is a fork of [omega-zero](https://github.com/oauramos/omega-zero) by **Otávio
([@oauramos](https://github.com/oauramos))**, who made nearly all of it.

- Based on [slot](https://github.com/BrandonKowalski/slot) by
  [Brandon T. Kowalski](https://github.com/BrandonKowalski) (GPL-3.0). The code that hosts the
  cores, with their saves, sound and input, is still largely his.
- [slot-fragile](https://github.com/fragilesilver/slot-fragile) by fragilesilver: the Nintendo DS
  card, the cart pigments, the idea of Gambatte and of kinder card writes, and the
  RetroAchievements client, which began in nickclyde's slot-plus. It runs on
  [rcheevos](https://github.com/RetroAchievements/rcheevos) (MIT), shipped in `System/licenses/`.
- [BaseOS](https://github.com/pvaibhav/BaseOS) by pvaibhav. The way to switch an H700 to HDMI and
  the protocol of the stick lights were found in pvaibhav's NextUI port.
- [FFmpeg](https://ffmpeg.org) (LGPL-2.1) plays the videos, as `System/ffmpeg`, built from its own
  source with no GPL parts; [Symphonia](https://github.com/pdeljanov/Symphonia) (MPL-2.0) decodes the
  music; [jpeg-decoder](https://github.com/image-rs/jpeg-decoder), [zip](https://github.com/zip-rs/zip2)
  and [roxmltree](https://github.com/RazrFalcon/roxmltree) read the pictures and the EPUBs. The
  reader's type is DejaVu, licence in `assets/`.
- Emulation by [mGBA](https://mgba.io) (MPL-2.0) and [gpSP](https://github.com/libretro/gpsp)
  (GPL-2.0) for the Game Boys; [FCEUmm](https://github.com/libretro/libretro-fceumm) (GPL-2.0)
  for the NES; [Snes9x](https://github.com/libretro/snes9x) (free for
  non-commercial use only) and [Supafaust](https://github.com/libretro/supafaust), Mednafen's
  snes_faust (GPL-2.0), for the SNES;
  [Beetle PCE Fast](https://github.com/libretro/beetle-pce-fast-libretro), Mednafen's pce_fast
  (GPL-2.0), for the PC Engine; [Genesis Plus GX](https://github.com/libretro/Genesis-Plus-GX)
  (free for non-commercial use only) for the Mega Drive, Game Gear and Master System; and
  [PCSX ReARMed](https://github.com/libretro/pcsx_rearmed) (GPL-2.0) and
  [SwanStation](https://github.com/libretro/swanstation) (GPL-3.0) for the PlayStation;
  [Gambatte](https://github.com/libretro/gambatte-libretro) (GPL-2.0) for the Game Boys; and
  [DSperate](https://github.com/beebono/DSperate) for the DS. Their
  licences and patches, and the source of all but mGBA, ship in `System/licenses/`.
- The card repair checks exFAT cards with fsck.exfat from
  [exfatprogs](https://github.com/exfatprogs/exfatprogs) (GPL-2.0), its source shipped beside it.
- Type is [Pixel Code](https://github.com/qwerasd205/PixelCode) by Qwerasd (SIL OFL 1.1); every
  icon is drawn as pixel art. The LCD mask is derived from GigaHerz's LCD3x.
- Cart labels come from [ScreenScraper](https://www.screenscraper.fr), fetched with your own
  account.

Cartridge is licensed under the GPL-3.0-or-later; see [LICENSE](LICENSE). omega-zero began in October
2026 as a modified version of slot, and Cartridge is a modified version of omega-zero. It is written with Claude, and reviewed and tested by its
maintainer. The site and these pictures are drawn with its
UI kit, [`assets/ui`](assets/ui).

Game Boy, Game Boy Color, Game Boy Advance, Nintendo Entertainment System, Famicom, Super Nintendo
Entertainment System and Super Famicom are trademarks of Nintendo. Mega Drive, Genesis, Game Gear and Master System are trademarks of Sega. PC Engine
and TurboGrafx-16 are trademarks of Konami. PlayStation is a
trademark of Sony Interactive Entertainment. Anbernic
is a trademark of its owner. This project is not affiliated with any of them.
