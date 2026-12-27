# Odin Port: To-Do (Starling 0.9.3)

Rule: finish a phase, test it on the phone, fix bugs, then start the next one.
Features in later phases still need their Sunrise hooks checked, so the order may change.

Current build: 0.9.4

## Next: test 0.9.4 on the phone
0.9.0 was partly played: it starts, Three Weirdos and quiz questions 2 and 3 worked, and beams drew.
0.9.1 fixes what was found but has not been played yet. If something is wrong, stand in that
room, type `/odin room` and send the reply.
- [ ] Terminal sim (Dungeon tab): each type can be finished by touch, squares are big enough, best time stays after a restart
- [ ] Croesus: green, gold and dark red runs, items still recognisable
- [ ] Chests box: the count matches the tab list
- [ ] Gyro Wand: ring where you look, red with a countdown after a cast (also as Mage)
- [ ] Mage beam: turn it on (Solve tab), a line follows your left click beam in a dungeon
- [ ] Warp box, party finder join alert, end-of-run summary
- [ ] Chest freeze: open a chest, run `/odin lag` right after the freeze and send the output
- [ ] More tab: each switch does what it says, and nothing changes while all are off
- [ ] Hide bar numbers: health, mana and defense go; secrets and skill XP stay; our boxes still update
- [ ] Croesus profit: with `odin_prices.json` saved, the two best chests are highlighted
- [ ] Own size: feet stay on the ground, held items and armour follow
- [ ] Sharp Shooter: marks stay while shooting, go on completion and after stepping off
- [x] It compiles in Starling and the game starts (0.9.0)
- [ ] Spring Boots: a red box shows where you land while charging, and goes after the jump (0.9.3)
- [ ] TPS: close to 20.0 next to FPS, and back again after changing server (0.9.3)
- [ ] Breaker charges: turn the box on (Dungeon tab), it counts down in a dungeon and hides when full (0.9.3)
- [ ] Map unlocking: only rooms you walked into show, with a grey square behind their doors
- [ ] Map doors: normal, wither and blood doors in the right gaps; a wither door turns normal once opened
- [ ] Quiz, first question: it is solved, or the question and options are printed in chat (send that line)
- [ ] Creeper Beams: a shot pair goes at once, and nothing is left after the chest appears
- [ ] `/odin secret import` with your pack files: the counts look right and secrets show in their rooms (0.9.2)
- [ ] `/odin lag` after a freeze (for example opening a chest): send the reply
- [ ] **Quiz**: the right button gets a green box and beam, and an alert names the answer
- [ ] `/odin room` names the room you are in (try several rooms, and big ones)
- [ ] Map box: rooms and your dot are in the right place
- [ ] Boulder: numbered boxes, the green one first; a box goes away when its button is clicked
- [ ] Ice Fill: green path on all three floors
- [ ] Creeper Beams: coloured pairs on the right lanterns
- [ ] Water Board: lever countdowns (stand in the room before anyone starts it)
- [ ] Teleport Maze: gold pads narrow down to one green pad
- [ ] Blaze: numbers in shooting order, 1 is next
- [x] Three Weirdos still works (0.9.0)
- [ ] F7/M7: Arrow Align numbers, terminal count, gate and core alerts
- [ ] F4/M4: Spirit Bear count and timer
- [ ] M7: dragon spawn alert, timer and health; relic cauldron beam
- [ ] Blood Camp: boxes where mobs stop, "Kill Mobs" alert, no boxes on pets
- [ ] Secret waypoints: click a secret, `/odin secret add chest`, and check it is there next run

## Phase 0: Foundation
- [x] Project files, `.smod` package
- [x] Location detection (area, zone, floor, lobby, slayer)
- [x] HUD boxes and `/odin` commands
- [x] Fix: zone was empty (Hypixel's custom icon)
- [x] Move boxes by touch (0.7.0 box editor, replaces the 0.3.1 chat buttons)
- [x] **Test:** compile works and the game starts
- [x] **Test:** `/odin where` in Hub, a mining island, a dungeon and a slayer quest

## Phase 1: Simple HUDs and chat (built in 0.2.0, tested)
- [x] Player display (health, defense, mana from the action bar)
- [x] Performance HUD (FPS, ping when the server reports one)
- [x] Quiver display
- [x] Spring Boots height
- [x] Ragnarock alert
- [x] Splits and personal bests
- [x] Tap-to-toggle chat menu (`/odin`, replaced by the 0.7.0 touch menu)
- [x] Hide the action bar's own numbers (0.9.4, needs testing)
- [x] Spring Boots landing box (0.9.3, needs testing)
- [x] TPS (0.9.3, needs testing)
- [x] **Test:** values match the game, boxes don't cover touch buttons

## Phase 2: Dungeon basics (built in 0.3.0, tested)
- [x] Dungeon state (floor, boss, team, class)
- [x] Map info (secrets, crypts, score, `/odin paul`)
- [x] Blessings, room secrets, puzzle list
- [x] Invincibility timers, boss tick timers
- [x] Terminal times, end-of-run summary
- [x] Terracotta timer (0.5.0)
- [x] Mimic kill detection (0.5.0, faster in 0.6.0)
- [ ] Per-player secret counts (needs Hypixel web API: not planned)
- [x] **Test:** full runs on a low floor, then F7 (terracotta and mimic came later, still to confirm)

## Phase 3: World markers (tested in 0.8.1)
- [x] Temporary (party chat) and saved waypoints
- [x] Starred mob boxes
- [x] Door and key highlights, key spawn alert
- [x] Etherwarp target preview
- [x] Secret clicked highlight
- [x] **Test:** everything works, fairy room door included

## Phase 4: Puzzle and boss solvers (display only, finished in 0.9.0, needs testing)
- [x] Terminal solver (highlights only, you do the clicking) - tested
- [x] Simon Says - tested
- [x] Arrows Device (marked and target blocks) - tested
- [x] Livid - tested
- [x] Three Weirdos - tested
- [x] Quiz (0.9.0 fix: reads the answers from chat, as Odin does)
- [x] Blaze, full order (0.9.0)
- [x] Boulder, Ice Fill, Creeper Beams, Water Board, Teleport Maze (0.9.0)
- [x] Arrow Align (0.9.0)
- [x] Terminal status, alerts and sound (0.9.0)
- [x] Spirit Bear, Wither Dragons, King Relics, Blood Camp (0.9.0)
- [ ] **Test:** list above
- Not made: Tic Tac Toe and Ice Path (Odin has no solver for them)
- Left out for now: Arrows Device aim spots, Quiz countdown, optimized Water and Ice Fill routes,
  custom terminal titles and click sounds, dragon priority and spray messages, puzzle and relic best
  times, Arrow Align click blocking (it changes your clicks, so it belongs under Parked)

## Phase 5: Dungeon map and secret waypoints (built in 0.9.0, needs testing)
- [x] Room scanning: names and facing of all 140 rooms Odin knows
- [x] Dungeon map box (rooms you have been near; Starling cannot read the map item, so no checkmarks,
  teammates or far rooms)
- [x] Secret waypoints per room (`/odin secret add [label] | remove | clear`)
- [x] Import Odin waypoint packs and export strings (`/odin secret import [file name]`)
- [ ] Route support: show the etherwarp steps of route packs (skipped on import now)
- [ ] **Test:** every room facing, map accuracy

## Phase 6: Extras
- [x] Tap-to-toggle menu screen (0.7.0, tested)
- [x] Party finder join alert (0.9.4, needs testing)
- [ ] Party finder stats (waits: needs web access)
- [x] Dungeon queue: warp cooldown (0.9.4, needs testing)
- [ ] Dungeon queue: auto requeue and kick (parked: ban risk)
- [x] Croesus: chest states and unclaimed count (0.9.4, needs testing)
- [x] Croesus: profit from a saved price file (0.9.4, needs testing)
- [x] Breaker display (0.9.3, needs testing)
- [ ] Room clear alert (waits: needs map checkmarks, which Starling cannot read)
- [x] Extra end-of-run stats (0.9.4, needs testing)
- [x] Gyro Wand area and cooldown (0.9.4, needs testing)
- [x] Mage beam line (0.9.4, needs testing)
- [x] Mage beam: hide the particles (0.9.4, needs testing)
- [x] Camera, hide teammates, own player size (0.9.4, needs testing)
- [x] Render optimizer: dying mobs, explosion particles, fire overlay (0.9.4, needs testing)
- [ ] Hide other players (waits: client mods cannot read an entity's UUID, so NPCs would go too)
- [ ] Render optimizer: falling blocks, lightning, XP orbs, dying armor stands, bone meal, fairy,
  weaver and tentacle heads (no client hook for them)
- [x] Custom own name in chat, action bar and name tag (0.9.4, needs testing)
- [ ] Custom name in the tab list, sidebar and menus (no client hook)
- [x] Terminal simulator (0.9.4, needs testing)
- [ ] Terminal simulator: Melody (left out: needs a timed row)
- [ ] **Test:** nothing breaks earlier phases

## Phase 7: Kuudra (last) (only splits exist so far)
- [ ] Kuudra info and tracker
- [ ] Supply, build and pearl helpers
- [ ] Fresh tools, No Pre, Vesuvius
- [ ] Remove perks, misc Nether features
- [ ] **Test:** each tier you play

## Parked: check Hypixel rules first (ban risk)
These send inputs, chat or clicks for you, or change how you click.
- Auto Sprint
- Command, pet, wardrobe and loadout keybinds, slot binds
- Chat commands and auto messages (melody message)
- Custom terminal GUI, leap menu
- Dungeon queue auto requeue and kick
- No Cursor Reset
- Note: the mimic party message (0.6.0) is already built and sends chat for you. Off by default.
