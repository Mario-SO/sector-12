# SECTOR 12

An arcade air traffic control game on a [TOTEMui](https://github.com/Mario-SO/totemui-rs) console.
All of it is played on the keyboard.

```sh
cargo run --release
```

Press the number of an aircraft to take over, and steer it through the ring of its own color. It then
lands by itself. Each landing grows the **pot** and the multiplier. **Bank** the pot to make it safe,
which resets the multiplier. A crash or an empty tank costs a strike and the whole pot. Meet the quota
of a shift, choose a way into the next one, take a card, and go again.

- **Chains**: landings within six seconds of each other pay more and more.
- **Focus** slows time down. Clean approaches, close shaves and landings charge it.
- **Parcels**: fly through one for fuel, cash, a shield, a higher multiplier or focus.
- **Intruders** come from the third shift on, and hunt what is not on final. Ram them with a jet.
- **Routes**: after a shift you choose the scenic route, the express or the red eye. The risky ones have
  a twist and a higher quota, and give two cards. The red eye also wipes a strike.
- **Combos**: ten pairs of cards do something extra together. The card screen says when one is close.
- **Bosses** end every third shift. Land Air Force One while everyone else stays out of its circle, ram
  the Mothership three times with jets, or land everyone from memory when the radar dies.
- **Replay**: every crash is kept, to watch again in slow motion from the pause menu or the report.
- **Daily run**: one airport and two cards a day, the same for everyone, and nothing from the hangar.
  `X` on the report copies the result as text, to paste to a friend.

| Key | In a run | In menus |
| --- | --- | --- |
| `1` to `9` | Take over that aircraft | Take that card |
| `W` `A` `S` `D` | Turn it. The way it already flies is faster, and the opposite way slower | Move |
| `Q` | Take over the next aircraft that waits | |
| `Space` | Bank the pot | Pick |
| `E` | Call the next aircraft early, for a higher multiplier | Pick |
| `F` | Slow time down, or let it go | |
| `Esc` | Pause | Back |
| `X` | | Copy the result of a daily run |
| `M` | Sound on or off | Sound on or off |
| `C` | Screen effects: full, soft or off | The same |
| `Cmd` `F`, `F11` | Full screen, or back. `Ctrl` `F` on Linux and Windows | The same |
| `Cmd` `Q` | Quit. `Ctrl` `Q` on Linux and Windows | The same |

Arrows, `Enter` and `Tab` work as well, as `WASD`, `E` and `Q`.

## What lasts between runs

- **Rank**: every run gives experience. The first ones unlock two new cards each, 21 in all.
- **Credits** buy equipment for every run after, contrails and screens, in the hangar. On a Mac also
  casings for the monitor.
- **Contracts**: three at a time, for more credits. They get harder and pay more.
- **Stars** open four more airports: storms, heavy traffic, a radar at night, and Groom Lake.

The career is in `~/.sector-12.json`. It is written when a run ends or something is bought, so closing
the window in the middle of a run loses that run. Delete the file to start over.

## Platforms

It is meant for macOS, Linux and Windows. Rust 1.100 or newer builds it everywhere.

- **Linux** needs a few packages. On Debian: `pkg-config cmake clang libasound2-dev libxkbcommon-dev
  libxkbcommon-x11-dev libwayland-dev libx11-xcb-dev libfontconfig-dev libfreetype-dev`, and a Vulkan
  driver to run it.
- **Windows** needs the Windows SDK, for `fxc.exe` and `rc.exe`.

`.github/workflows/build.yml` tests and builds all three on GitHub, and a tag like `v1.0.0` puts them in
a release. `packaging/mac.sh` makes the Mac app, for Apple and Intel. The builds are not signed with a
paid certificate, so macOS and Windows warn whoever downloads them.

On a Mac the window has no title bar: it is the casing of a monitor, and any part of it moves it.

In a larger window, or full screen, everything is drawn larger. That needs one more line of GPUI than
is public, so `vendor/` has a copy of it too.

`packaging/icon.swift` draws the icon, and `packaging/icons.sh` makes the files from it. On Linux, put
`sector-12.desktop` into `~/.local/share/applications` and `sector-12.png` into `~/.local/share/icons`
to see it.

The screen is one shader, `src/crt.wgsl`. `build.rs` translates it to Metal and HLSL. GPUI has no
place for a shader over the whole window, so `vendor/` has copies of its three renderers with one.

## Where things are

- `src/game.rs`: the rules of a run. The numbers to tune are the constants at the top.
- `src/game/`: the bosses, the combos and routes, and the recording for the replay.
- `src/airport.rs`: the airports, and how hard each one is.
- `src/career.rs`: ranks, prices, contracts and the file.
- `src/pilot.rs`: the bot that flies behind the menus, and that measures the balance.
- `src/map.rs`, `src/sprite.rs`: what is drawn over the scope.
- `src/crt.wgsl`, `src/crt.rs`: the glass of the screen.
- `src/motion.rs`: shock waves, points in flight, and panels that slide in.
- `src/view.rs`, `src/view/`: the console, the keys, the panels and the menus.
- `src/sound.rs`: the synth and the band.

```sh
cargo test                                      # the rules
cargo test balance -- --ignored --nocapture     # how far the bot gets
cargo run --features screenshot -- some/folder  # check the input, and draw pictures
```
