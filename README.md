![Odin Port: one eye on the dungeon, running on Starling](assets/banner.svg)

# Odin Port

> Odin gave up an eye to see more. You only have to type `/odin`.

A client-side **Hypixel SkyBlock** HUD and dungeon helper for **Starling 0.9.3**,
ported from [odtheking/Odin](https://github.com/odtheking/Odin) and rewritten in Rust.
The solvers only **show** you the answer. The clicking is still your job.

## What's in the hall

| | |
|---|---|
| 🛡️ **Vitals** | Health, defense, mana, FPS, TPS, ping, quiver, Spring Boots height, Breaker charges |
| ⏱️ **Time** | Dungeon and Kuudra splits, best times, terminal times, run summary |
| 🗺️ **Dungeons** | Map box, room names, score, secrets, crypts, blessings, mimic detection |
| 🎒 **Extras** | Croesus chest states and count, Gyro Wand area and cooldown, mage beam, Croesus profit, warp cooldown, party finder join alert, terminal simulator |
| 📍 **Markers** | Waypoints, secret waypoints per room, door and key boxes, starred mobs, etherwarp preview, Spring Boots landing box |
| 👁️ **More tab** | Hide bar numbers, teammates, dying mobs, explosions, fire; no front camera; own name and size (all off at first) |
| 🧩 **Puzzles** | Quiz, Blaze, Boulder, Ice Fill, Creeper Beams, Water Board, Teleport Maze, Three Weirdos |
| ⚔️ **Bosses** | Terminals, Simon Says, Arrow Align, Livid, Spirit Bear, Wither Dragons, King Relics, Blood Camp |

## Getting started

1. Open the `odin_port.smod` package with Starling. This repository holds the source, not the package.
2. Go to **Options > Mods**, enable it, press **Compile**, then restart.
3. Open the menu with the **Odin** button on the pause menu, **Options > Mods > Config**, or `/odin`.

## Commands

| Command | What it does |
|---|---|
| `/odin` | Open the menu |
| `/odin hud` / `/odin hud reset` | Move your boxes / put them back |
| `/odin toggle <name>` | Turn a box on or off |
| `/odin way` | Party and saved waypoints |
| `/odin secret add [label]` | Mark a secret (also `remove`, `clear`, `clear all`) |
| `/odin secret import [file name]` | Load Odin waypoint packs from the mod's config folder |
| `/odin sim [name]` | Practice terminals: `panes`, `rubix`, `numbers`, `starts`, `select` |
| `/odin prices` | Reload the chest price file and show its age |
| `/odin name <text>` / `/odin name off` | Your name on your own screen (`&` colour codes) |
| `/odin size <x> <y> <z>` | Your own player's drawn size, -1 to 3 |
| `/odin pb` | Your best times |
| `/odin paul` | Add Paul's +10 to the score |
| `/odin where` / `/odin room` / `/odin doors` | What the mod thinks it sees, handy for bug reports |
| `/odin lag` / `/odin lag reset` | Worst frame and slowest mod hooks, to tell whether a freeze is the mod |

## Waypoint packs

Put your Odin pack files in the folder that holds `odin_port.txt`. `/odin secret import` reads every
`.json` file there with "waypoint" in its name; add a file name to load just that one. Pack JSON and
a saved export string both work. Route (etherwarp) steps are skipped for now.
`/odin secret clear all` removes every saved point, including your own.

## Chest prices

The mod does no networking. Save <https://lb.odtheking.com/averages/7day> as `odin_prices.json` in the
folder that holds `odin_port.txt`, then `/odin prices`, and turn on Croesus profit (More tab).

## Where the saga stands

**Version 0.9.4.** Most features up to 0.8.1 have been tested on a phone.
A first play test of 0.9.0 found that the map showed the whole dungeon without its doors, the first
quiz question was not solved and shot Creeper Beams seemed to stay. The 0.9.1 fixes for these, and
the rest of the 0.9.0, 0.9.2, 0.9.3 and 0.9.4 additions, are **not yet play-tested**.
If something looks wrong, stand in that room, type `/odin room` and send the reply.

See the [changelog](CHANGELOG.md) and the [roadmap](TODO.md). Kuudra helpers are saved for last.

## Play fair

Hypixel's [Allowed Modifications](https://support.hypixel.net/hc/en-us/articles/6472550754962) page says
all use of mods is at your own risk, that anything outside its allowed categories should be assumed
disallowed, and names mini-maps as not permitted. This mod has a dungeon map box and solvers: read the
page and decide for yourself what to turn on.
The optional `mimic-party` message sends chat for you and is off by default.

## Credits

- **Odin** by [odtheking](https://github.com/odtheking/Odin), the original mod
- **Starling port** by [notKRISHNA007](https://github.com/notKRISHNA007)

Released under the [BSD 3-Clause License](LICENSE). This port is not affiliated with or endorsed by the Odin author or Hypixel.
