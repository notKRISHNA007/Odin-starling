# Changelog

Newest first.

## 0.9.3

not yet play-tested. Spring Boots now draws a red box where you will land (World tab switch, or
/odin way toggle spring-box). The performance box shows the server's TPS. New Breaker charges box
for the Dungeon Breaker in your hotbar (Dungeon tab, off by default), hidden when full.

## 0.9.2

not yet play-tested. /odin secret import now reads every .json file with "waypoint" in its name in the
config folder, so packs need no renaming, or one file by name (/odin secret import my pack.json). It
also reads Odin's export string saved to a file. The reply counts what each file gave. Etherwarp steps
of route packs are skipped for now. New: /odin secret clear all removes the saved points of all rooms.

## 0.9.1

fixes from the first 0.9.0 play test, not yet play-tested themselves. The map shows only rooms you
have walked into, with a grey square behind each of their doors, and now draws normal, wither and
blood doors. Quiz: answers match despite different apostrophes, spacing or case, in either order,
and a question nothing matches is printed in chat for you to report. Creeper Beams: a shot pair goes
at once and all are cleared once the reward chest appears. /odin lag shows the worst frame and the
slowest mod hooks of the last minute (/odin lag reset). The room scanner does less repeated reading.

## 0.9.0

fixed the Quiz solver (it now reads the answers from chat and marks the button). Room scanning
and a dungeon map box. New solvers: Boulder, Ice Fill, Creeper Beams, Water Board, Teleport Maze, Arrow
Align, Spirit Bear, Wither Dragons, King Relics, Blood Camp, terminal status. Blaze shows the full order.
Secret waypoints per room: /odin secret add [label] | remove | clear | import (reads an Odin pack file
saved as odin_waypoints.json beside odin_port.txt). /odin room tells what the mod sees, for bug reports.

## 0.8.1

the fairy room's exit door shows from the rooms next to it.

## 0.8.0

solvers (Solve tab): terminals, Simon Says, Sharp Shooter, Livid, Three Weirdos, Quiz, Blaze.
Display only. Blaze marks the lowest and highest one, as room names are not read yet.
Menu works with on-screen and gamepad controls; HUD boxes can be dragged. The score box shows
this room's secrets. Door check looks higher and always shows doors close by; /odin doors lists them.

## 0.7.0

touch menu and box editor. Starred mobs get a box that stays with the mob (no more glow).
Only the current room's doors are shown ("All doors" switch for the old view). Less work per tick.
Fixed: run data carrying into the next run, chat lines faking keys, Paul +10 not being saved.

## 0.6.0

filled door and key boxes, key spawn alert, faster mimic detection, optional party message (/odin way toggle mimic-party).

## 0.5.0

etherwarp preview, wither/blood door and key highlight, terracotta timer, mimic kill detection.

## 0.4.0

party and saved waypoints (/odin way), starred mob glow, clicked secret boxes.

## 0.3.1

move boxes by tapping chat buttons (/odin pad), no dragging needed.

## 0.3.0

dungeon basics. Score and map info, room secrets, puzzles, blessings, team (off by default),
mask/Phoenix timers, F7 boss timers, terminal times, end-of-run summary. /odin paul adds Paul's +10.
Not in: per-player secret counts (needs Hypixel's web API), terracotta timer and mimic kill detection
(need block/entity tracking). Timers use real time, so server lag shifts them.

## 0.2.0

fixes the missing zone; action bar stats, FPS/ping, quiver, Spring Boots height,
Ragnarock alert, dungeon/Kuudra splits with best times; tappable menu and new HUD style.
Not in yet: hiding the action bar's own numbers, the Spring Boots landing box, TPS.
