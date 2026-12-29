# Odin Port: every tab and switch

The menu has nine tabs: HUD, Dungeon, World, Solve, Points, Times, More, Kuudra and Party. The names below are the menu's own labels, in the same order and groups. Each line after a label says what the switch does when it is on.

Open the menu with `/odin`. See [commands.md](commands.md) for the commands.

## HUD

The boxes on your screen. Turn a box on to show it, and move boxes with `/odin hud`.

- **Area**: the island or area you are in, such as Hub.
- **Zone**: the zone name from the sidebar, such as Village.
- **Floor**: the dungeon floor, such as F7, from the sidebar.
- **Slayer**: your slayer quest, or the usual zone for that slayer.
- **Lobby**: the Hypixel server id, such as m12AB. Off by default.
- **Health**: your current and maximum health.
- **Mana**: your current and maximum mana.
- **Defense**: your Defense stat.
- **Overflow mana**: overflow mana, shown while you have some.
- **Vitality**: your vitality, while the action bar shows it.
- **Effective HP**: health with defense counted in.
- **Speed**: your Speed stat.
- **FPS/TPS/ping**: frames per second, server ticks per second and ping.
- **Quiver**: which arrow you use and how many are left.
- **Spring boots**: Spring Boots jump height in blocks, worked out from sounds.
- **Splits**: run splits and times, with the current split in yellow.
- **Alerts**: short alerts, such as Mimic killed!, for a few seconds. Score, chest limit, Ragnarock, saves and keys alerts also play a sound.
- **Warp cooldown**: countdown after a party member enters a dungeon.
- **Gyro cooldown**: seconds until your Gyrokinetic Wand is ready again.

**Style** (same tab):

- **Stat bars**: thin bars under health and mana.
- **Colour**: the accent colour of the boxes (Blue, Green, Purple and the others in the menu).
- **Backdrop**: None, Soft or Solid behind the boxes.
- **Text size**: S, M or L.

## Dungeon

- **Score**: dungeon score with secrets found and needed, crypts, deaths and bats. Crypts are red, yellow or green as the count rises.
- **Room secrets**: secrets found in your current room, such as 2/4.
- **Puzzles**: puzzle names with done or failed marks, and unknown ones.
- **Blessings**: your dungeon blessings and their levels, such as Power 19.
- **Team**: teammates with their class and level, or dead.
- **Mask timers**: Spirit, Bonzo and Phoenix save timers and cooldowns.
- **Boss timers**: boss timers such as Goldor, the storm and Fire Freeze.
- **Dungeon map**: rooms, doors and teammates. A white check means cleared, a green one that all secrets are found too, a red cross a failed puzzle. A black `?` marks a room you have not seen. The entrance has no check.
- **Breaker charges**: Dungeon Breaker charges left, hidden when full.
- **Chests**: unclaimed chests from the tab list, in dungeon or hub.
- **Secrets on map**: shows on the map how many secrets you found in a room.
- **Teammate letters**: puts a teammate's first letter by their dot on the map, two letters if two names start alike.
- **Room clear alert**: shows "Room Cleared!" or "Room Complete!" for the room you are in. Off by default. New in 0.9.7.
- **Map arrow**: your marker on the map. The button shows the current arrow: Mint, White, Chevron or Beam.
- **Paul +10**: adds Mayor Paul's +10 to the dungeon score.
- **Terminal sim**: opens the terminal practice screen (see `/odin sim` in [commands.md](commands.md)). Its practice ping goes from 0 to 500 ms.

## World

- **Low-risk mode**: turns off the features most likely to break Hypixel's rules, and gives them back when you turn it off again. Turning a risky switch on by hand ends the mode. It lowers the risk but does not remove it. Hypixel does not say that the features it turns off are allowed. See [the FAQ](faq.md#ban-risk).
- **Marker style**: a button. Markers are drawn as Corners, Box (full box edges) or Fill (filled faces).
- **Marker colours**: a button. Soft, Classic or White.
- **Starred mobs**: boxes starred dungeon mobs outside the boss fight. The boxes do not fade, and a dead mob has no box.
- **Doors and keys**: outlines doors in your room and dropped keys.
- **All doors**: outlines every loaded door, not just your room's.
- **Secret clicks**: outlines secret chests, levers and skulls you click.
- **Etherwarp**: previews your Etherwarp landing spot, green or red. Signs, banners, pressure plates and tripwire hooks stop it.
- **Party points**: shows party members' waypoints for 60 seconds.
- **Terracotta**: shows a countdown on a flower pot until terracotta returns.
- **Mimic alert**: alerts when a Mimic is killed.
- **Spring boots box**: draws a box where Spring Boots will land you.

## Solve

Helpers for puzzles and bosses. The solvers only show the answer. The clicking is still yours, except that the wrong-click blocking switches can change a tap.

Puzzles:

- **Three Weirdos**: colours the chests: green holds the reward.
- **Quiz**: marks the correct Quiz answer and names it in an alert.
- **Blaze**: numbers the Blazes in the order to shoot them.
- **Boulder**: numbers the boxes to click in the Boulder room.
- **Ice Fill**: draws the path through the Ice Fill room.
- **Creeper Beams**: draws each pair of lit beams in its own colour.
- **Water Board**: shows the levers to click, with countdowns and labels such as "CLICK ME!", "CLICK AGAIN!", "WAIT", "WATER OFF", "PUT BACK" and "STOP SNEAKING". It follows the levers themselves, so a lost tap or a teammate's pull does not throw it off.
- **Teleport Maze**: colours usable pads and the best one.
- **Tic Tac Toe**: boxes the best square. Join early, ideally move one.
- **Ice Path**: draws where to hit the silverfish, and which way.
- **Faster Water Board**: uses the quicker, harder lever times.
- **Faster Ice Fill**: shows the optimized, harder paths.
- **Quiz countdown**: counts down to Oruo's next question.

Floor 7:

- **Terminals**: highlights the answer on dungeon terminals. Never clicks.
- **Simon Says**: outlines the buttons in the order to press.
- **Sharp Shooter**: marks targets: hit red, the lit one green.
- **Arrow Align**: shows how many clicks each frame needs.
- **Wither Dragons**: warns when each M7 Wither Dragon spawns; shows health.
- **King Relics**: marks the spot for the King Relic in your hotbar slot 9.
- **Terminal status**: counts boss terminals and announces the gate and core.
- **Server lag lost**: the time the server has fallen behind, in boss timers.
- **Shooter aim spots**: where to aim at Sharp Shooter to hit two targets.
- **Unfinished terminals**: boxes on F7 terminals, devices and levers not done.
- **Terminal look: Custom** (or **Overlay**): F7 terminals as big squares, drawn by the mod. One tap sends at most one click, and in Rubix only forward taps count. Escape (back) closes the terminal. Off by default. New in 0.9.7.
- **Block wrong terms**: drops wrong terminal taps and too-early last ones, by finger and with the MOUSE button too. Off by default. Working since 0.9.7. With the MOUSE button, the game does not say which button was pressed, so in Rubix only panes that are already right are blocked. A blocked tap may leave the pane on your pointer until the server next updates the window.
- **Block wrong Align**: drops a click on an arrow that is already right. Sneak to click anyway.
- **Block wrong Simon**: drops a press on the wrong button. Sneak to press anyway.
- **Block extra starts**: drops start button presses past the limit in round one. Sneak to press anyway.
- **Terminal size**: a stepper for the size of the custom terminal squares (S, M or L).
- **Max start clicks**: a stepper, shown when **Block extra starts** is on.

Other bosses:

- **Livid**: marks the real Livid with a green box and a tag.
- **Spirit Bear**: Spirit Bear kill count and timer in the F4 or M4 boss.
- **Blood Camp**: mob timers, Watcher countdown, Kill Mobs alert.

Secrets:

- **Secret waypoints**: shows your saved secret spots in each dungeon room.
- **Route points**: boxes from route packs; etherwarp ticks them off.
- **Trapped chests**: red box on trapped secret chests until the Mimic dies.
- **Secret chime**: a sound when you click a secret, or kill a bat or pick up an item at one.

Other:

- **Croesus chests**: colours Croesus chests by unopened, opened or done.
- **Gyro Wand area**: draws a ring on the wand's target, red while recharging.
- **Mage beam**: draws a line along each Mage beam in dungeons.
- **Leap helper**: class colours and names on the leap menu heads.
- **Hide mob names**: hides name tags of mobs without a star.

## Points

- Your saved waypoints on this island, each with an [X] to remove it.
- **Save spot**: saves where you stand.
- Shows "No points here" when the island has none.

## Times

- Your best times, one line each. Shows "No best times yet" at first.

## More

Each switch hides or changes something in SkyBlock:

- **Hide bar numbers**: hides health, mana and vitality numbers on the action bar. Defense stays.
- **Hide beam particles**: hides all firework sparks in dungeons. Needs Mage beam on.
- **Hide players**: hides other real players in SkyBlock, and their name tags. Use `/odin players` to see what it is doing.
- **No front camera**: stops the camera switching to the front view.
- **Hide dying mobs**: hides mobs in SkyBlock as soon as they start to die.
- **Hide explosions**: hides explosion particles in SkyBlock.
- **Hide fire overlay**: hides the fire shown on screen when you burn.
- **Custom own name**: shows your name as the text set with `/odin name`. It reads "Name: /odin name" until you set one.
- **Croesus profit**: shows the profit of each Croesus chest and of a dungeon chest you open.
- **Hide hearts**: hides Minecraft's hearts in SkyBlock.
- **Hide armor bar**: hides Minecraft's armour bar in SkyBlock.
- **Hide food bar**: hides the food bar in SkyBlock. Mount and air bar stay.
- **Hide XP bar**: hides the XP bar and level, horse jump bar too.
- **Hide range**: a stepper for how far away other players are hidden: all, or 1, 2, 3, 5, 8 or 16 blocks.
- **Held item size**: a stepper from 30% to 150%, reset to 100%.

## Kuudra

- **Health box**: Kuudra's health on the screen.
- **Kuudra box**: a box around Kuudra.
- **Kuudra HP tag**: health written in front of Kuudra.
- **Scaled T5 health**: tier 5: show last quarter as 240M.
- **Build box**: freshers, builders and ballista build percent.
- **Fresh box**: who has fresh tools, and for how long.
- **Tracker box**: Kuudra loot, key costs, profit and run times.

Supplies:

- **Supply pickups**: beacons where crates can be picked up.
- **Drop-off spots**: beacons on empty drop-off spots.
- **Spot names**: names over the crate spots.
- **Supply times**: chat line with the time of each supply.
- **No Pre alert**: tells you when your pre or second is missing.
- **Crate priority**: says where to go when a crate is missing.
- **Advanced crates**: harder crate routes in some cases.

Build:

- **Unfinished piles**: beacons on unfinished build piles.
- **Stun alert**: alert to go stun at 93% build (tier 3+).

Pearls:

- **Pearl spots**: where to stand and aim for pearls.
- **Nearest pearl only**: only aim blocks for the nearest spot.
- **Pearl aim points**: aim dots worked out from where you stand.

Chests and perks:

- **Chest profit**: profit of Kuudra reward chests.
- **Vesuvius marks**: colour your runs in the Vesuvius menu.
- **Dim unused perks**: darkens perks you don't need in Perk Menu.
- **Keep stun perks**: keeps Human Cannonball bright for stunners.

Tracker:

- **Reset tracker**: a button. Tap it twice to reset.

## Party

Party messages and commands. **Send party messages** and **Party actions** start off. While a master is off, the rows under it say "Needs Send messages:" or "Needs Party actions:". Hypixel may ban for party commands, so read [the FAQ](faq.md#ban-risk) first.

Messages:

- **Send party messages**: lets the mod write in chat for you.

Dungeon:

- **Mimic killed**: tells the party the Mimic died.
- **Prince killed**: tells the party the Prince died.
- **Bat killed**: tells the party a Bat was killed.
- **Blaze solved**: tells the party Blaze is solved.
- **Leaped to**: tells the party who you leaped to.
- **Mask and pet procs**: tells the party a mask or Phoenix saved you.
- **Rag strength**: tells the party your Ragnarock strength.
- **I was kicked!**: tells the party you were kicked.

Floor 7:

- **Simon Says**: tells the party your Simon Says progress.
- **Melody progress**: tells the party your Melody progress.
- **Melody position**: sends where you are when Melody opens.

Kuudra:

- **FRESH**: says FRESH when you get Fresh Tools.
- **Missing crate**: tells the party your missing crate.
- **Mana drain**: tells the party when you drain mana.

Replies:

- **Reply to commands**: answers party chat commands.
- **Share spot and item**: lets replies give your spot and item.
- **Downtime**: lists downtime and sends your own reason.
- **Reply in guild**: answers commands in guild chat.
- **Reply in msgs**: answers commands in private messages.
- **Reply in co-op**: answers commands in co-op chat.

Actions:

- **Party actions**: lets the mod run party commands. Hypixel may ban.

Requeue:

- **Requeue dungeons**: starts a new dungeon after a run. Only one requeue per run.
- **Requeue Kuudra**: starts a new Kuudra after a run.
- **Stop if one leaves**: no requeue if someone leaves.
- **Extra stats**: asks for extra stats after a dungeon.
- **Requeue delay**: a stepper for the wait before a requeue. `/odin stop` cancels a requeue that is waiting, and also works before the run ends.

Auto kick:

- **Auto kick**: kicks joiners who break your rules.
- **Kick same class**: kicks a class the party already has.
- **Remember kicked**: kicks again anyone kicked before.
- **Say why kicked**: says the reason before an auto kick.
- **Min level**: a stepper for the minimum level.
- **Clear kicked**: a button that clears the list of kicked players.

Party commands:

- **!warp**: members can make you warp the party.
- **!allinvite**: members can turn on all invite.
- **!kick**: members can make you kick someone.
- **!f1 !m1 !t1**: members can make you queue a floor.
- **!pt**: members can take or move leader.
- **!promote**: members can get promoted.
- **!demote**: members can demote someone.
- **!kickoffline**: members can kick offline players.
- **!boop**: members can make you boop someone.

Invites:

- **!reinv**: members can ask to be invited again.
- **!invite in msgs**: shows a tap-to-invite line for !invite.
- **Invite, no asking**: invites anyone who messages !invite.
