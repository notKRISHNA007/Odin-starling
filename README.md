![Odin Port: one eye on the dungeon, running on Starling](assets/banner.svg)

# Odin Port

> Odin gave up an eye to see more. You only have to type `/odin`.

A client-side **Hypixel SkyBlock** HUD and dungeon helper for **Starling 0.9.3**,
ported from [odtheking/Odin](https://github.com/odtheking/Odin) and rewritten in Rust.
The solvers only **show** you the answer. The clicking is still your job.

## What's in the hall

| | |
|---|---|
| 🛡️ **Vitals** | Health and mana bars, defense, effective health, speed, overflow mana, vitality, FPS, TPS, ping, quiver, Spring Boots height, Breaker charges |
| 🧱 **HUD** | Boxes in columns that close up when empty, snapping, docking and Undo in the editor, up to three alerts, 6 colours, 3 backgrounds, 3 text sizes |
| ⏱️ **Time** | Dungeon and Kuudra splits, best times, terminal times, run summary |
| 🗺️ **Dungeons** | Map box with direction, room checks, unknown rooms, door colours, teammates, map arrow and room secrets, room names, score, secrets, crypts, blessings, mimic detection, trapped chests, secret chime, leap helper, Melody practice |
| 🎒 **Extras** | Croesus chest states, count and profit, Gyro Wand, mage beam, warp cooldown, party finder join alert, terminal simulator |
| 📍 **Markers** | Waypoints, secret waypoints per room, door and key boxes, starred mobs, etherwarp preview, Spring Boots landing box, soft marker colours and styles |
| 👁️ **More tab** | Hide bar numbers, hearts, armour, food and XP bars, other players (at any distance, or within a set range under Hide range), dying mobs, explosions, fire; no front camera; custom own name (all off at first) |
| 🧩 **Puzzles** | Quiz, Blaze, Boulder, Ice Fill, Creeper Beams, Water Board, Teleport Maze, Three Weirdos, Tic Tac Toe, Ice Path |
| ⚔️ **Bosses** | Terminals, Simon Says, Arrow Align, Livid, Spirit Bear, Wither Dragons, King Relics, Blood Camp, wrong-click blocking, custom terminal screen |
| 🔥 **Kuudra** | Health box, supply, build and pearl helpers, Fresh timers, missing pre alert, reward chest profit, Vesuvius colours, perk menu, run tracker (off) |
| 👥 **Party** | Party messages, replies to party chat commands, auto requeue and auto kick, leader commands, extra stats. Both masters are off at first |

## Getting started

1. Open the `odin_port.smod` package with Starling. This repository holds the source, not the package.
2. Go to **Options > Mods**, enable it, press **Compile**, then restart.
3. Open the menu with the **Odin** button on the pause menu, **Options > Mods > Config**, or `/odin`.

Each switch in the menu has a short line that says what it does.

## Commands

| Command | What it does |
|---|---|
| `/odin` | Open the menu |
| `/odin hud` / `/odin hud reset` | Move your boxes / put them back |
| `/odin toggle <name>` | Turn a box on or off |
| `/odin item <30-150>` / `/odin item reset` | Held item size, in percent |
| `/odin way` | Party and saved waypoints |
| `/odin secret add [label]` | Mark a secret (also `remove`, `clear`, `clear all`) |
| `/odin secret import [file name]` | Load Odin waypoint packs from the mod's config folder |
| `/odin sim [name]` | Practice terminals: `panes`, `rubix`, `numbers`, `starts`, `select`, `melody` |
| `/odin prices` / `/odin prices update` | Show the chest price file's age / load a newer one |
| `/odin name <text>` / `/odin name off` | Your name on your own screen (`&` colour codes) |
| `/odin players` | Whether Hide players is on, its distance, and how many players it sees |
| `/odin coords [text]` | Send your coordinates to party chat, with a note if you add one |
| `/odin stop` | Cancel a requeue that is waiting |
| `/odin pb` | Your best times |
| `/odin paul` | Add Paul's +10 to the score |
| `/odin where` / `/odin room` / `/odin doors` | What the mod thinks it sees, handy for bug reports |

## Waypoint packs

Put your Odin pack files in the folder that holds `odin_port.txt`. `/odin secret import` reads every
`.json` file there with "waypoint" in its name; add a file name to load just that one. Pack JSON and
a saved export string both work. Route packs also load their route points. Run
`/odin secret import` again for packs you imported before 0.9.5.
`/odin secret clear all` removes every saved point, including your own.

## Chest prices

The mod does no networking. Save <https://lb.odtheking.com/averages/7day> as `odin_prices.json` in the
folder that holds `odin_port.txt`, then `/odin prices update`, and turn on Croesus profit (More tab).
The mod has built-in prices too. The newer of the two is used.

## Map checks and wrong clicks

- The map checks (white, green and red) are worked out by the mod, because a mod cannot read the
  real map picture. One may be missing, and in a big room you must have walked through it.
- Wrong-click blocking on the normal terminal window also works by finger and with the MOUSE button.
  With the MOUSE button the game does not say which button was pressed, so in the colour terminal
  (Rubix) only panes that are already right are blocked. A blocked tap may leave the pane on your
  pointer until the server next updates the window. The mod keeps blocking while it is there.
- The custom screen ("Terminal look: Custom") is the mod's own screen over the terminal. One tap sends
  at most one click, and Rubix only takes forward taps. Escape (back) closes the terminal.

## Where the saga stands

**Version 0.9.7.** Most features up to 0.8.1 have been tested on a phone.
A first play test of 0.9.0 found that the map showed the whole dungeon without its doors, the first
quiz question was not solved and shot Creeper Beams seemed to stay. The 0.9.1 fixes for these, and
the rest of the 0.9.0, 0.9.2, 0.9.3, 0.9.4, 0.9.5, 0.9.6 and 0.9.7 additions, are **not yet play-tested**.
If something looks wrong, stand in that room, type `/odin room` and send the reply.

See the [changelog](CHANGELOG.md) and the [roadmap](TODO.md).

## Ban risk

Hypixel's [Allowed Modifications](https://support.hypixel.net/hc/en-us/articles/6472550754962) page
allows only some kinds of mods and says to assume anything else is disallowed. It names mini-maps as
not allowed and calls automation strictly disallowed. Use this mod at your own risk. Read the page and decide for yourself what to turn on.

- **Low-risk mode** (World tab) turns off what is most likely to break those rules. It lowers the
  risk but does not remove it.
- **Wrong-click blocking** (the four "Block wrong" switches on the Solve tab) and **Terminal look:
  Custom** change your clicks. Hypixel does not say that they are allowed. Low-risk mode turns them off.
- **The Party tab** is the riskiest part. It sends chat and commands for you, so it is off by default.

## Credits

- **Odin** by [odtheking](https://github.com/odtheking/Odin), the original mod
- **Starling port** by [notKRISHNA007](https://github.com/notKRISHNA007)

Released under the [BSD 3-Clause License](LICENSE). This port is not affiliated with or endorsed by the Odin author or Hypixel.
