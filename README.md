# Odin Port (Starling 0.9.3)
Client-side Hypixel SkyBlock HUD, ported from odtheking/Odin (see LICENSE).
Install: open odin_port.smod with Starling, Options > Mods, enable, Compile, restart.
Menu: the "Odin" button on the pause menu, Options > Mods > Config, or /odin.
Commands: /odin | hud (move boxes) | hud reset | toggle <name> | way | pb | paul | where

0.2.0: fixes the missing zone; action bar stats, FPS/ping, quiver, Spring Boots height,
Ragnarock alert, dungeon/Kuudra splits with best times; tappable menu and new HUD style.
Not in yet: hiding the action bar's own numbers, the Spring Boots landing box, TPS.

0.3.0: dungeon basics. Score and map info, room secrets, puzzles, blessings, team (off by default),
mask/Phoenix timers, F7 boss timers, terminal times, end-of-run summary. /odin paul adds Paul's +10.
Not in: per-player secret counts (needs Hypixel's web API), terracotta timer and mimic kill detection
(need block/entity tracking). Timers use real time, so server lag shifts them.

0.3.1: move boxes by tapping chat buttons (/odin pad), no dragging needed.

0.4.0: party and saved waypoints (/odin way), starred mob glow, clicked secret boxes.

0.5.0: etherwarp preview, wither/blood door and key highlight, terracotta timer, mimic kill detection.

0.6.0: filled door and key boxes, key spawn alert, faster mimic detection, optional party message (/odin way toggle mimic-party).

0.7.0: touch menu and box editor. Starred mobs get a box that stays with the mob (no more glow).
Only the current room's doors are shown ("All doors" switch for the old view). Less work per tick.
Fixed: run data carrying into the next run, chat lines faking keys, Paul +10 not being saved.

0.8.0: solvers (Solve tab): terminals, Simon Says, Sharp Shooter, Livid, Three Weirdos, Quiz, Blaze.
Display only. Blaze marks the lowest and highest one, as room names are not read yet.
Menu works with on-screen and gamepad controls; HUD boxes can be dragged. The score box shows
this room's secrets. Door check looks higher and always shows doors close by; /odin doors lists them.

0.8.1: the fairy room's exit door shows from the rooms next to it.

0.9.0: fixed the Quiz solver (it now reads the answers from chat and marks the button). Room scanning
and a dungeon map box. New solvers: Boulder, Ice Fill, Creeper Beams, Water Board, Teleport Maze, Arrow
Align, Spirit Bear, Wither Dragons, King Relics, Blood Camp, terminal status. Blaze shows the full order.
Secret waypoints per room: /odin secret add [label] | remove | clear | import (reads an Odin pack file
saved as odin_waypoints.json beside odin_port.txt). /odin room tells what the mod sees, for bug reports.
