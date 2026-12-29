# Changelog

Newest first.

## 0.9.9

Fixes:

- Minimap checks follow each starred mob. A room no longer gets a check while its mobs are still alive, and a missed one comes when you walk back to it.
- Minimap: two rooms cleared close together both count, and a big room waits until you have seen all of it.
- Minimap: the entrance has no check. The question mark is black, like on the game's map.
- Runs: a new run on the same server starts clean. The score, timers and marks of the last run are gone.
- Secrets: killing a bat or picking up an item takes the waypoint next to it, with the chime. A waypoint you have just added stays.
- Markers: no box on a dead mob, and starred boxes do not fade. Hide mob names works, and a locked chest tried again chimes.
- `/odin way remove` only removes a waypoint on this island.
- Etherwarp helper: works in the front view. Signs and pressure plates stop it.
- Hide players: no floating name tags, and newcomers are hidden at once.
- Water Board: no "WATER OFF" while there are pulls left, and it waits 12 seconds before it takes over a board. Water let in while you were away is handled.
- Creeper Beams: the boxes go once the tab list has the puzzle as done.
- Livid is found from the wool at any moment. Dragon boxes stay while the dragon lives, and two at once are both named.
- The gate stays "open" when it is blown early.
- Sharp Shooter marks go when you step on the plate again.
- Arrow Align numbers count down with your taps at once.
- Terminals: with blocking on, a right press on the normal window is no longer taken by the cover. Quick double taps on Rubix work. A chosen golden apple counts as done. Items without a name go by their English name.
- Melody keeps its row. The practice clock starts when the screen is up, and "Again" sits in the bottom row.
- Party: one requeue per run. A floor command replaces a waiting requeue. Only a kick for a low level is remembered, and classes survive `/p list`. Downtime asked for in a run left early is forgotten, and a rejoin into the same run keeps every reason not to requeue.
- HUD editor: a dragged box keeps its own width and side. Undo skips presses that changed nothing.
- A failed save is tried again, and a damaged file never replaces the backup.
- Defense and Effective HP stay in your boxes while other text is on the action bar.
- A coloured own name no longer colours the rest of the line.
- Kuudra tracker box fills in the first session.

New:

- Minimap: the title under the map shows found and all secrets, and turns green when all are found.
- Minimap: two letters when two teammates' names start alike.
- Terminals: practice ping (0 to 500 ms).
- Profit: the profit of a dungeon reward chest you open. More drops and shards have prices.
- `/odin stop` also works before the run ends.

Changed:

- Minimap: teammates' dots move smoothly, and one out of view stays faded for 15 seconds. Secret counts are larger and lie under the dots. The nearest rooms are read first. The line in the score box is dropped while the map is on.
- Score box: shows secrets found and needed, and crypts in red, yellow or green.
- Alerts for score, chest limit, Ragnarock, saves and keys also play a sound.
- The 270 mark says its time too.
- `/odin secret remove` says what it removed.
- Far waypoint names grow.
- Hide bar numbers also hides vitality.
- HUD editor: "-" then "+" is the same size. Page arrows dim at the ends.
- Puzzles: a solver that shows nothing for 3 seconds says "layout not recognised" once.
- Boss: F7 also saves Necron and Total times.

## 0.9.8

Fixes:

- Room clear alert: "Room Cleared!" is white and "Room Complete!" is green, like the check marks on the map. Both were red.
- Water Board: the solver follows the levers and the gates themselves instead of counting your taps. A tap that did not pull, a lever pulled twice or a teammate's pull no longer throws it off, and it no longer goes quiet too early. If a run fails it says "WATER OFF", waits for the board to drain, then gives a new plan for the gates that are still shut. It can also take over a board somebody else has started ("PUT BACK"), and it says "STOP SNEAKING" when sneaking keeps a lever from moving.
- Boulder: a step is done when the box has really moved, not when you tap. A lost tap comes back, and a teammate's push counts.
- Teleport Maze: the pad you stepped on is marked as used too.
- Ice Fill: three more versions of the room are recognised, and each floor shows as soon as it is known.
- Tic Tac Toe: keeps giving advice after a lost tap or a teammate's move.
- Three Weirdos: a line said before the NPC or the chest is loaded is no longer lost.
- Blaze: blazes far away stay in the list, so it no longer says "solved" too early.
- Quiz: updated answers, 69 unique minions.
- Secret waypoints on chests, levers and skulls stay until you open them, also when you walk past. A locked chest's waypoint comes back.
- Sharp Shooter: the marks stay when the server lags.
- Blood camp keeps mobs you walk away from. A dragon's messages no longer stop after one died unseen. A relic's time is only saved once it is really placed.
- The room is kept while you stand in a doorway.

Changed:

- Creeper Beams: eleven pair colours, so no two pairs share one.
- Boss and dungeon countdowns follow the server's time, so lag no longer shifts them.
- Team box: new place left of the crosshair, off the hearts and the hotbar. A box you moved yourself stays.

## 0.9.7

Fixes:

- In 0.9.6, wrong-click blocking and "Terminal look: Custom" did not work at all. The mod took every
  terminal for one with an item on the pointer, so nothing was blocked and the custom screen did not
  show.
- In 0.9.6 they could also not hear fingers or the MOUSE button on a chest screen. The custom screen
  is now the mod's own screen over the terminal, and blocking on the normal window stops the click
  before it is sent.
- On the custom screen, Escape (back) closes the terminal with one press.
- `/odin where` has a line about terminals: the look, whether the custom screen is up and if not why,
  and the clicks sent and blocked since you last asked.
- Score: a teammate's "Prince Killed!" and "Bat Killed!" party messages count too, one bat per player.
- The secret click box and chime use the block you tapped, also with tap controls.
- Blaze: a dead blaze loses its number at once.

New:

- New switch "Room clear alert" (off by default). It shows "Room Cleared!" or "Room Complete!" for the room you are in.

Changed:

- Much less work in chests, terminals, the leap menu, Croesus and Vesuvius: items are read only when something changed, not every frame.
- Low-risk mode also switches off Tic Tac Toe, Ice Path, the aim spots and the unfinished terminals.
- Terminal practice: Numbers has 14 numbers like the real one. Its best time starts over.

## 0.9.6

New:

- Dungeon map: a white check means the room is cleared, a green check means cleared with all secrets
  (or with none to find), and a red cross means a failed puzzle. A `?` marks rooms you have not seen.
  Doors have their own colours: wither doors are plain black, blood doors are red. Teammates show on
  the map too.
- The map checks are worked out by the mod, because it cannot read the real map picture. One may be
  missing, and in a big room you must have walked through it.
- "Map arrow" on the Dungeon tab picks one of four arrows. White is the default.
- "Secrets on map" and "Names on map" on the Dungeon tab.
- Softer world markers, with "Marker style" and "Marker colours" on the World tab.
- New solvers: Tic Tac Toe and Ice Path.
- New Solve options: Faster Water Board, Faster Ice Fill, Quiz countdown, Shooter aim spots,
  Unfinished terminals, the Livid safe countdown (with the Livid switch), a dragon line and dragon
  best times (with Wither Dragons).
- Wrong-click blocking, all off by default: Block wrong terminal clicks, Block wrong Arrow Align
  clicks, Block wrong Simon Says clicks and Block wrong on start. Sneaking lets a click through in
  Arrow Align, Simon Says and on the start button.
- "Terminal look: Custom" draws F7 terminals as big squares, with "Terminal size" for the square size.
  It is off by default.
- `/odin players` says whether Hide players is on, its distance, and how many players it sees.

Changed:

- Less lag: screens are no longer drawn twice as they open, the pause menu's Odin button is added from
  the game tick, and there is less work per frame and per tick in dungeons. Hide players no longer
  searches the whole world.
- Hide players hides every real player at any distance by default. The old distance setting is reset
  to all. It also hides players whose name is not known, and it never hides you.
- Own player size is removed, to cut lag. Held item size stays. Old settings files still load.
- Hide dying mobs is unchanged.

## 0.9.5

New:

- HUD: boxes stack in columns and close up when empty. Snapping, docking and Undo in the editor.
  Up to three alerts at once. New boxes for speed, effective health, overflow mana and vitality, and
  health and mana bars. 6 colours, 3 backgrounds and 3 text sizes.
- Menu: every tab is the same size. Solve switches are in groups, and each switch has a help line.
  New Kuudra and Party tabs.
- Low-risk mode (World tab) turns off everything most likely to break Hypixel's rules.
- Held item size, 30 to 150% (More tab, `/odin item <30-150>`, `/odin item reset`).
- More tab: hide vanilla hearts, armour, food and XP bars.
- Map shows the direction you face and the room's secrets.
- Prices are built into the mod, with their date. `/odin prices update` loads a newer
  `odin_prices.json`, and the newer of the two is used.
- Kuudra: health box and tag (Kuudra is found by its size), supply, build and pearl helpers,
  Fresh timers, a missing pre alert, reward chest profit, Vesuvius colours, a perk menu that dims
  unused perks, and a run tracker (off by default).
- Dungeons: route points of route packs load (run `/odin secret import` again for old imports),
  trapped chests, a secret chime, a leap helper, a server lag lost line, hiding of mob names, and
  Melody practice in `/odin sim melody`.
- Party tab, both masters off by default: party messages, replies to party chat commands, auto
  requeue, auto kick (by minimum level, a second player of the same class, or a player kicked
  before), leader commands (!warp, !kick, !allinvite, !f1 to !t5, !pt, !promote, !demote, !reinv,
  !kickoffline), !boop, !invite, and extra stats at the end of a run.
- `/odin coords [text]` sends your coordinates to party chat. `/odin stop` cancels a waiting requeue.

Fixed:

- Dragging in the editor no longer loses the box when it is near the bottom of the screen.
- Dead zones at the edges of the screen are gone.
- One tap can no longer delete a waypoint.
- Saving no longer stutters.
- Croesus cost is no longer read as 0.
- An empty custom name no longer hides your own name.
- Alerts no longer replace each other.
- A box you drag in the editor is drawn on top of the others.
- Prices are read at startup.
- A change made just before you quit the game is saved.

## 0.9.4

New, all display only:

- Croesus menu: runs are tinted green (unopened), gold (a chest opened) or dark red (no more chests),
  and a Chests box (Dungeon tab, off by default) counts unclaimed chests, with one alert above 55.
- Croesus profit (More tab, off by default): in the chest preview the two best chests are highlighted
  and each chest's profit is listed, from a price file you save yourself (/odin prices). Items with
  no price are named as unknown.
- Gyro Wand: a ring of radius 10 on the block you look at, red on cooldown, and a Gyro cooldown box.
- Mage beam: a line along firework beams in dungeons, off by default. Its particles can be hidden too
  (More tab).
- New More tab, everything off by default: hide the action bar's health, mana and defense numbers;
  hide dungeon teammates (all or within a distance); no front camera on F5; hide dying mobs,
  explosion particles and the fire overlay; a custom name for yourself (/odin name) in chat, the
  action bar and your name tag, on your screen only; your own player size (/odin size).
- Terminal simulator: Panes, Rubix, Numbers, Starts with and Select all, with best times
  (Dungeon tab > Terminal sim, or /odin sim [name]). In Rubix a tap only steps forward. No Melody.
- Warp cooldown box after a party member enters a dungeon.
- Party finder: an alert with the name and class of whoever joins.
- A short summary of score, bits, EXP and your stats at the end of a run.

Fixed:

- A settings file that could not be read is no longer written over. Saving replaces the file in one
  step and a `.bak` copy of the last good one is kept.
- Sharp Shooter marks now clear when you complete the device, and when it resets.
- `/odin secret add` no longer uses a block clicked in another room.
- Terminal slots are read again only when they change.
- Gyro Wand cooldown only counts still particles, as Odin does.

## 0.9.3

Spring Boots now draws a red box where you will land (World tab switch, or
/odin way toggle spring-box). The performance box shows the server's TPS. New Breaker charges box
for the Dungeon Breaker in your hotbar (Dungeon tab, off by default), hidden when full.

## 0.9.2

/odin secret import now reads every .json file with "waypoint" in its name in the
config folder, so packs need no renaming, or one file by name (/odin secret import my pack.json). It
also reads Odin's export string saved to a file. The reply counts what each file gave. Etherwarp steps
of route packs are skipped for now. New: /odin secret clear all removes the saved points of all rooms.

## 0.9.1

Fixes from the first 0.9.0 play test. The map shows only rooms you
have walked into, with a grey square behind each of their doors, and now draws normal, wither and
blood doors. Quiz: answers match despite different apostrophes, spacing or case, in either order,
and a question nothing matches is printed in chat for you to report. Creeper Beams: a shot pair goes
at once and all are cleared once the reward chest appears. The room scanner does less repeated reading.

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
