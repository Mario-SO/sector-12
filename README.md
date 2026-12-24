<h1 align="center"><img src="packaging/icon.png" width="48" alt="Pixel jet on a green radar screen"> SECTOR 12</h1>

<p align="center">
  <a href="https://github.com/Mario-SO/sector-12/actions/workflows/build.yml"><img src="https://github.com/Mario-SO/sector-12/actions/workflows/build.yml/badge.svg?branch=main" alt="Build status on main"></a>
  <img src="https://img.shields.io/badge/Rust-1.100%2B-b85c36?style=flat" alt="Rust 1.100 or newer">
  <img src="https://img.shields.io/badge/macOS%20%2F%20Linux%20%2F%20Windows-45566b?style=flat" alt="macOS, Linux and Windows">
  <a href="https://github.com/Mario-SO/totemui-rs"><img src="https://img.shields.io/badge/built_with-TOTEMui-14846d?style=flat" alt="Built with TOTEMui"></a>
  <a href="https://www.gpui.rs/"><img src="https://img.shields.io/badge/GPUI-6258a8?style=flat" alt="GPUI"></a>
</p>

**Arcade air traffic control, all on the keyboard.** Every landing raises the stakes. Bank your points now, or squeeze in one more plane before those two cross paths?

SECTOR 12 doubles as a playable demo of [totemui-rs](https://github.com/Mario-SO/totemui-rs), the pixel-sharp component kit for GPUI. Mario-SO built both.

<p align="center">
  <a href="https://github.com/Mario-SO/sector-12/blob/main/docs/media/trailer.mp4"><img src="docs/media/play.gif" width="800" alt="Numbered planes converge on matching runway rings as the pot grows on the right. Open the trailer with sound."></a><br>
  <a href="https://github.com/Mario-SO/sector-12/blob/main/docs/media/trailer.mp4">Watch the trailer, with sound</a> · 48 seconds
</p>

## Play

You'll need Rust 1.100 or newer. On Linux or Windows, check the [platform setup](#platform-setup) first.

```sh
git clone https://github.com/Mario-SO/sector-12.git
cd sector-12
cargo run --release
```

Press **Enter** on **Fly Salt Harbor**. Your first shift starts with one runway.

1. Press a plane's **number**. Steer with **WASD** or the **arrow keys**.
2. Fly through the ring that matches its color. The plane lands itself.
3. Press **Space** to bank the pot. Banking resets your multiplier. A crash or an empty tank costs you the pot and a strike.

**Try a chain.** Land another plane within six seconds to earn more. If things get tight, press **F** to slow time. Clean approaches, close shaves and landings refill your focus.

## One more shift

Meet your quota to keep flying. Take the **Scenic Route** for one card, or try **Express** or **Red Eye** for two. Both raise the quota and add a twist. Clear Red Eye and you erase a strike, too.

<table>
<tr>
<td width="50%"><img src="docs/media/cards.gif" alt="The first shift clears and the route selector moves from Scenic Route to Red Eye."></td>
<td width="50%"><img src="docs/media/mothership.gif" alt="A big red flying saucer cuts across the radar above the runways."></td>
</tr>
<tr>
<td><strong>Find ten combos.</strong> Autothrottle and Chain Reaction give you Conveyor Belt. Each landing counts twice in a chain. Watch for combo hints as you pick.</td>
<td><strong>Ram the Mothership.</strong> Three hits with a jet bring it down. Your jet bounces off, ready for another pass.</td>
</tr>
</table>

Every third shift ends with a boss. You might get the Mothership, escort **Air Force One** while keeping its circle clear, or face **Lights Out** and land everyone from memory.

- Fly through **parcels** for fuel, cash, a shield, a higher multiplier or more focus.
- From shift three, **intruders** hunt planes that haven't reached final approach. Send a jet to ram them.

**Wondering where it all went wrong?** Watch the crash again in slow motion, from the pause menu or the report.

<p align="center"><img src="docs/media/crash.gif" width="560" alt="A replay in the style of an old video tape: two planes meet head-on in slow motion and burst into sparks."></p>

## Back at the hangar

<table>
<tr>
<td width="50%"><img src="docs/media/airports.gif" alt="The globe spins between airports as the selection moves down the flight list."></td>
<td width="50%"><img src="docs/media/casings.gif" alt="The macOS hangar previews Office Beige, Army Green and Clear Plastic monitor casings."></td>
</tr>
<tr>
<td><strong>Earn stars.</strong> Clear shifts 1, 3 and 5 at each airport to unlock new places to fly.</td>
<td><strong>Spend credits.</strong> Buy bigger tanks or insurance for future runs. Pick a contrail and a screen tint. On macOS you can even swap the monitor casing.</td>
</tr>
</table>

Stars open four more airports. Storms block your commands at **Cape Thunder**. **Neon City** opens a third runway in shift two. At **Polar Night**, planes fade between radar sweeps. At **Groom Lake**, something hunts them from the start.

<table>
<tr>
<td width="33%"><a href="docs/media/storms.png"><img src="docs/media/storms.png" alt="Cape Thunder: two round storms sit on the radar while rain falls across it."></a></td>
<td width="33%"><a href="docs/media/polar-night.png"><img src="docs/media/polar-night.png" alt="Polar Night: northern lights over the radar, and planes that fade until the next sweep."></a></td>
<td width="33%"><a href="docs/media/groom-lake.png"><img src="docs/media/groom-lake.png" alt="Groom Lake in slow motion: a pink flying saucer glows in the middle of the traffic."></a></td>
</tr>
<tr>
<td align="center">Cape Thunder</td>
<td align="center">Polar Night</td>
<td align="center">Groom Lake</td>
</tr>
</table>

Every run earns experience. Early ranks unlock two cards each, with 21 cards in all. You also have three contracts at a time. They get harder and pay more credits as you go.

**Daily run** gives everyone the same airport and two cards, with no hangar upgrades. The date sets the challenge. Everything works offline. Press **X** on the report to copy your result and send it to a friend.

<details>
<summary><strong>Where your career is saved</strong></summary>

The game saves to `~/.sector-12.json` when a run ends or you buy something. Closing the window mid-run loses that run. To start over, quit and remove the save file.

</details>

## Keyboard controls

| Key | In a run | In menus |
| --- | --- | --- |
| `1`–`9` | Select a plane | Pick a card or route |
| `W` `A` `S` `D` or arrows | Steer. Press along the heading to speed up or against it to slow down | Move |
| `Q` or `Tab` | Select the next waiting plane | |
| `Space` | Bank the pot | Confirm |
| `E` or `Enter` | Call the next plane early to raise the multiplier | Confirm |
| `F` | Toggle slow motion | |
| `Esc` | Pause | Back |
| `X` | | Copy the daily result |
| `M` | Toggle sound | Toggle sound |
| `C` | Cycle CRT effects (full, soft, off) | Same |
| `F11` or `Mod+F` | Toggle full screen | Same |
| `Mod+M` | Minimize | Same |
| `Mod+Q` or `Mod+W` | Quit | Same |

`Mod` means **Cmd** on macOS and **Ctrl** on Linux and Windows.

## Inside the TOTEMui console

The radar, the flight strips and even the little light beside your chosen gear use [totemui-rs](https://github.com/Mario-SO/totemui-rs).

| On the screen | TOTEMui components |
| --- | --- |
| [Radar](src/map.rs) | `Scope` draws the radar. `ScopePlot` positions the game's artwork. `Label` names runways and `Marker` flashes where the next plane will enter. |
| [Flight desk](src/view/run.rs) | `Table` lists the flights. `Meter` shows fuel, focus and quota progress. `Sparkline` traces the pot and `Log` carries radio messages. |
| [Airport picker and console](src/view.rs) | `Globe` shows the airports. `Header` and `Panel` organize the console. `Bindings` handles the keys. |
| [Menus and report](src/view/menus.rs) | `StateLamp` marks gear in use. `Delta` compares your score with your best. |

[Get started with totemui-rs](https://github.com/Mario-SO/totemui-rs#readme). It's a Rust port of [TOTEMui by Iltimas Doha](https://github.com/iltimasd/totemui).

## Platform setup

**macOS** has been playtested. On **Linux**, tests and an automated playthrough without a window pass. **Windows** compiles. Neither Linux nor Windows has had a playtest in a real window yet. If you try either, [tell us how it went](https://github.com/Mario-SO/sector-12/issues).

Only macOS has the draggable monitor casing and the casing choices in the hangar. Linux and Windows use a standard window frame.

<details>
<summary><strong>Linux packages and Vulkan</strong></summary>

On Debian or Ubuntu, install the build dependencies and a Vulkan driver. This example uses Mesa.

```sh
sudo apt-get update
sudo apt-get install pkg-config cmake clang libasound2-dev libxkbcommon-dev \
  libxkbcommon-x11-dev libwayland-dev libx11-xcb-dev libfontconfig-dev \
  libfreetype-dev mesa-vulkan-drivers libvulkan1 fonts-dejavu-core
```

To see the icon, copy [sector-12.desktop](packaging/sector-12.desktop) to `~/.local/share/applications`, and [icon.png](packaging/icon.png) to `~/.local/share/icons/sector-12.png`.

</details>

**Windows** needs the Windows SDK for `fxc.exe` and `rc.exe`.

## Under the hood

<details>
<summary><strong>How the picture and sound work</strong></summary>

The aircraft are [pixel art written as text](src/sprite.rs). A [small synth](src/sound.rs) makes every sound, including the music. The game loads no audio files.

One [WGSL shader](src/crt.wgsl) gives the whole window its CRT look. [build.rs](build.rs) translates it to Metal and HLSL. [vendor/](vendor/) contains copies of GPUI and three of its renderers with [small changes](vendor/README.md) to scale the console and apply the shader to the finished frame.

</details>

<details>
<summary><strong>Source guide and builds</strong></summary>

- [Run rules and tuning constants](src/game.rs) · [Bosses](src/game/boss.rs) · [Routes and combos](src/game/deck.rs) · [Replay and other game logic](src/game/)
- [Airports and hazards](src/airport.rs) · [Career, contracts and prices](src/career.rs) · [Autopilot for menus and balance tests](src/pilot.rs)
- [Console and keyboard](src/view.rs) · [Panels and menus](src/view/) · [Map](src/map.rs) · [Motion](src/motion.rs) · [CRT settings](src/crt.rs)

The [build workflow](.github/workflows/build.yml) runs tests and builds on all three platforms. On a Mac, [packaging/mac.sh](packaging/mac.sh) builds a universal app for Apple silicon and Intel. [packaging/icons.sh](packaging/icons.sh) generates the platform icons from [the Swift drawing](packaging/icon.swift).

</details>

<details>
<summary><strong>Tests, screenshots and filming</strong></summary>

Run these from the repository root.

```sh
cargo test
cargo test balance -- --ignored --nocapture
mkdir -p pictures
cargo run --features screenshot -- pictures
```

The balance test shows how far the bot gets. The last command checks keyboard input and renders pictures without opening a window.

To remake the clips, install FFmpeg and bc. [film.sh](packaging/film.sh) records the gameplay and synth audio. [cut.sh](packaging/cut.sh) replaces the GIFs and trailer in [docs/media](docs/media/).

```sh
packaging/film.sh clips
packaging/cut.sh clips
```

</details>
