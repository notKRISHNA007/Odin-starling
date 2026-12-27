//! Help lines for the switches in the touch menu and the More tab. Each line
//! says in plain words what the player sees when the switch is on. Names are
//! the same as the switch tables in `menu.rs`, `lib.rs` and `extras.rs`.

/// Switch name and its help line, at most 60 characters each.
const HELP: &[(&str, &str)] = &[
    // HUD widgets (menu.rs HUD)
    ("area", "The island or area you are in, such as Hub."),
    ("zone", "The zone name from the sidebar, such as Village."),
    ("floor", "The dungeon floor, such as F7, from the sidebar."),
    ("slayer", "Your slayer quest, or the usual zone for that slayer."),
    ("lobby", "The Hypixel server id, such as m12AB. Off by default."),
    ("health", "Your current and maximum health."),
    ("mana", "Your current and maximum mana."),
    ("defense", "Your Defense stat."),
    ("perf", "Frames per second, server ticks per second and ping."),
    ("quiver", "Shows which arrow you use and how many are left."),
    ("spring", "Spring Boots jump height in blocks, worked out from sounds."),
    ("splits", "Run splits and times, with the current split in yellow."),
    ("alert", "Short alerts, such as Mimic killed!, for a few seconds."),
    ("warp", "Countdown after a party member enters a dungeon."),
    ("gyrocd", "Seconds until your Gyrokinetic Wand is ready again."),
    ("overflow", "Overflow mana, shown while you have some."),
    ("vitality", "Your vitality, while the action bar shows it."),
    ("ehp", "Effective health: health with defense counted in."),
    ("speed", "Your Speed stat."),
    ("bars", "Thin bars under health and mana."),
    // Dungeon widgets (menu.rs DUNGEON)
    ("score", "Dungeon score with room secrets, crypts, deaths and bats."),
    ("room", "Secrets found in your current room, such as 2/4."),
    ("puzzles", "Puzzle names with done or failed marks, and unknown ones."),
    ("blessings", "Your dungeon blessings and their levels, such as Power 19."),
    ("team", "Teammates with their class and level, or dead."),
    ("saves", "Spirit, Bonzo and Phoenix save timers and cooldowns."),
    ("ticks", "Boss timers such as Goldor, the storm and Fire Freeze."),
    ("map", "A small map of the dungeon rooms you have walked into."),
    ("breaker", "Dungeon Breaker charges left, hidden when full."),
    ("chests", "Unclaimed chests from the tab list, in dungeon or hub."),
    // Dungeon score bonus (lib.rs "paul")
    ("paul", "Adds Mayor Paul's +10 to the dungeon score."),
    // World flags (menu.rs WORLD)
    ("mobs", "Boxes starred dungeon mobs outside the boss fight."),
    ("doors", "Outlines doors in your room and dropped keys."),
    ("all-doors", "Outlines every loaded door, not just your room's."),
    ("secrets", "Outlines secret chests, levers and skulls you click."),
    ("ether", "Previews your Etherwarp landing spot, green or red."),
    ("party", "Shows party members' waypoints for 60 seconds."),
    ("terracotta", "Shows a countdown on a flower pot until terracotta returns."),
    ("mimic", "Alerts when a Mimic is killed."),
    ("mimic-party", "Sends Mimic Killed! to party chat for you. Off by default."),
    ("spring-box", "Draws a box where Spring Boots will land you."),
    // Solvers, puzzles and boss helpers (lib.rs SOLVE)
    ("terminals", "Highlights the answer on dungeon terminals. Never clicks."),
    ("simon", "Outlines Simon Says buttons in the order to press."),
    ("sharp", "Marks Sharp Shooter targets: hit red, the lit one green."),
    ("livid", "Marks the real Livid with a green box and a tag."),
    ("weirdos", "Colours Three Weirdos chests: green holds the reward."),
    ("quiz", "Marks the correct Quiz answer and names it in an alert."),
    ("blaze", "Numbers Blazes in the order to shoot them."),
    ("boulder", "Numbers the boxes to click in the Boulder room."),
    ("icefill", "Draws the path through the Ice Fill room."),
    ("beams", "Draws each pair of lit Creeper Beams in its own colour."),
    ("water", "Shows Water Board levers to click, with countdowns."),
    ("tpmaze", "Colours usable Teleport Maze pads and the best one."),
    ("align", "Shows how many clicks each Arrow Align frame needs."),
    ("bear", "Spirit Bear kill count and timer in the F4 or M4 boss."),
    ("dragons", "Warns when each M7 Wither Dragon spawns; shows health."),
    ("relics", "Marks the spot for the King Relic in your hotbar slot 9."),
    ("camp", "Blood Camp: mob timers, Watcher countdown, Kill Mobs alert."),
    ("terms", "Counts boss terminals and announces the gate and core."),
    ("waypoints", "Shows your saved secret spots in each dungeon room."),
    ("croesus", "Colours Croesus chests by unopened, opened or done."),
    ("gyro", "Draws a ring on the wand's target, red while recharging."),
    ("beam", "Draws a line along each Mage beam in dungeons."),
    // More tab switches (extras.rs SWITCHES)
    ("bar-numbers", "Hides health, mana and defense numbers on the action bar."),
    ("beam-particles", "Hides all firework sparks in dungeons. Needs Mage beam on."),
    ("hide-players", "Hides teammates in dungeons, within the range you pick."),
    ("no-front-cam", "Stops the camera switching to the front view."),
    ("death-anim", "Hides mobs in SkyBlock as soon as they start to die."),
    ("explosions", "Hides explosion particles in SkyBlock."),
    ("fire-overlay", "Hides the fire shown on screen when you burn."),
    ("own-name", "Shows your name as the text set with /odin name."),
    ("size", "Your own player size in SkyBlock, set with /odin size."),
    ("profit", "Shows the profit of each Croesus chest."),
    ("hide-hearts", "Hides Minecraft's hearts in SkyBlock."),
    ("hide-armor", "Hides Minecraft's armour bar in SkyBlock."),
    ("hide-food", "Hides the food bar in SkyBlock. Mount and air bar stay."),
    ("hide-xp", "Hides the XP bar and level, horse jump bar too."),
    // World tab: turns the riskier features off together.
    ("low-risk", "Turns off what most likely breaks Hypixel's rules. No guarantee."),
];

/// The help line for a switch, or `None` when the name has none.
pub fn text(name: &str) -> Option<&'static str> {
    HELP.iter().find(|(switch, _)| *switch == name).map(|(_, line)| *line)
}
