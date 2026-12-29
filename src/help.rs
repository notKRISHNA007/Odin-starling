//! Help lines for the switches in the touch menu and the More tab. Each line
//! says in plain words what the player sees when the switch is on. Names are
//! the same as the switch tables in `menu.rs`, `lib.rs` and `extras.rs`.

/// Switch name and its help line, at most 80 characters each, with a period at the end.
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
    ("map", "Rooms, doors and teammates. White check cleared, green all secrets, red failed."),
    ("breaker", "Dungeon Breaker charges left, hidden when full."),
    ("chests", "Unclaimed chests from the tab list, in dungeon or hub."),
    ("map-secrets", "Shows on the map how many secrets you found in a room."),
    ("map-names", "Puts a teammate's first letter by their dot, two if letters match."),
    ("room-clear", "Says when your room is cleared, and when its secrets are all found."),
    ("map-arrow", "Your map marker: a mint or white arrow, a chevron or a beam."),
    // Marker settings (World tab)
    ("marker-style", "Markers as corners, full box edges or filled faces."),
    ("marker-colors", "Soft colours, the old bright ones, or white waypoints."),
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
    ("tictactoe", "Boxes the best square. Join early, ideally move one."),
    ("icepath", "Draws where to hit the silverfish, and which way."),
    ("water-opt", "Water Board uses the quicker, harder lever times."),
    ("ice-opt", "Ice Fill shows the optimised, harder paths."),
    ("quiz-timer", "Counts down to Oruo's next question. Uses Boss timers."),
    ("aim", "Where to aim at Sharp Shooter to hit two targets."),
    ("inactive", "Boxes on F7 terminals, devices and levers not done."),
    ("term-gui", "F7 terminals as big squares. A wrong square does nothing, by touch too."),
    ("block-terms", "Drops wrong terminal taps and too-early last ones, by finger and MOUSE too."),
    ("block-align", "Arrow Align: drops clicks on arrows already right. Sneak to click anyway."),
    ("block-simon", "Drops a press on the wrong Simon Says button. Sneak to press anyway."),
    ("block-start", "Simon Says: drops start presses past the limit in round one. Sneak to press."),
    // More tab switches (extras.rs SWITCHES)
    ("bar-numbers", "Hides health, mana, defense and vitality numbers on the action bar."),
    ("beam-particles", "Hides all firework sparks in dungeons. Needs Mage beam on."),
    ("hide-players", "Hides other real players in SkyBlock. See /odin players."),
    ("no-front-cam", "Stops the camera switching to the front view."),
    ("death-anim", "Hides mobs in SkyBlock as soon as they start to die."),
    ("explosions", "Hides explosion particles in SkyBlock."),
    ("fire-overlay", "Hides the fire shown on screen when you burn."),
    ("own-name", "Shows your name as the text set with /odin name."),
    ("profit", "The profit of each Croesus chest and of a dungeon chest you open."),
    ("hide-hearts", "Hides Minecraft's hearts in SkyBlock."),
    ("hide-armor", "Hides Minecraft's armour bar in SkyBlock."),
    ("hide-food", "Hides the food bar in SkyBlock. Mount and air bar stay."),
    ("hide-xp", "Hides the XP bar and level, horse jump bar too."),
    // Solve tab, secrets, leaping and lag (lib.rs SOLVE)
    ("route", "Boxes from route packs; etherwarp ticks them off."),
    ("trapped", "Red box on trapped secret chests until Mimic dies."),
    ("chime", "A sound when you click a secret, or kill a bat or pick up an item at one."),
    ("leap", "Class colours and names on the leap menu heads."),
    ("lag-lost", "Time the server has fallen behind, in boss timers."),
    ("plain-names", "Hides name tags of mobs without a star."),
    // Terminal simulator (termsim.rs)
    ("melody", "Practise the Melody terminal."),
    // Kuudra boxes (menu.rs KUUDRA)
    ("kuudra", "Kuudra's health on the screen."),
    ("build", "Freshers, builders and ballista build percent."),
    ("fresh", "Who has fresh tools, and for how long."),
    ("ktracker", "Kuudra loot, key costs, profit and run times."),
    // Kuudra switches (kuudra.rs SWITCHES)
    ("k-box", "Box around Kuudra."),
    ("k-hp", "Health written in front of Kuudra."),
    ("k-scaled", "Tier 5: show last quarter as 240M."),
    ("k-pickup", "Beacons where crates can be picked up."),
    ("k-drop", "Beacons on empty drop-off spots."),
    ("k-names", "Names over the crate spots."),
    ("k-times", "Chat line with the time of each supply."),
    ("k-piles", "Beacons on unfinished build piles."),
    ("k-stun", "Alert to go stun at 93% build (tier 3+)."),
    ("k-nopre", "Tell you when your pre or second is missing."),
    ("k-crate", "Say where to go when a crate is missing."),
    ("k-advanced", "Harder crate routes in some cases."),
    ("k-pearls", "Where to stand and aim for pearls."),
    ("k-pearl-near", "Only aim blocks for the nearest spot."),
    ("k-pearl-aim", "Aim dots worked out from where you stand."),
    ("k-chests", "Profit of Kuudra reward chests."),
    ("k-vesuvius", "Colour your runs in the Vesuvius menu."),
    ("k-perks", "Darken perks you don't need in Perk Menu."),
    ("k-stunperks", "Keep Human Cannonball bright for stunners."),
    // Party tab (announce.rs and actions.rs SWITCHES)
    ("a-send", "Lets the mod write in chat for you."),
    ("a-mimic", "Tells the party the Mimic died."),
    ("a-prince", "Tells the party the Prince died."),
    ("a-bat", "Tells the party a Bat was killed."),
    ("a-blaze", "Tells the party Blaze is solved."),
    ("a-leap", "Tells the party who you leaped to."),
    ("a-saves", "Tells the party a mask or Phoenix saved you."),
    ("a-ss", "Tells the party your Simon Says progress."),
    ("a-rag", "Tells the party your Ragnarock strength."),
    ("a-melody", "Tells the party your Melody progress."),
    ("a-melody-at", "Sends where you are when Melody opens."),
    ("a-fresh", "Says FRESH when you get Fresh Tools."),
    ("a-nopre", "Tells the party your missing crate."),
    ("a-mana", "Tells the party when you drain mana."),
    ("a-dt", "Lists downtime and sends your own reason."),
    ("a-replies", "Answers party chat commands."),
    ("a-share", "Lets replies give your spot and item."),
    ("a-kicked", "Tells the party you were kicked."),
    ("a-guild", "Answers commands in guild chat."),
    ("a-private", "Answers commands in private messages."),
    ("a-coop", "Answers commands in co-op chat."),
    ("p-act", "Lets the mod run party commands. Hypixel may ban."),
    ("p-requeue", "Starts a new dungeon after a run."),
    ("p-requeue-k", "Starts a new Kuudra after a run."),
    ("p-leave", "No requeue if someone leaves."),
    ("p-autokick", "Kicks joiners who break your rules."),
    ("p-dupes", "Kicks a class the party already has."),
    ("p-remember", "Kicks again anyone kicked before."),
    ("p-why", "Says the reason before an auto kick."),
    ("p-warp", "Members can make you warp the party."),
    ("p-allinvite", "Members can turn on all invite."),
    ("p-kick", "Members can make you kick someone."),
    ("p-join", "Members can make you queue a floor."),
    ("p-transfer", "Members can take or move leader."),
    ("p-promote", "Members can get promoted."),
    ("p-demote", "Members can demote someone."),
    ("p-reinvite", "Members can ask to be invited again."),
    ("p-kickoffline", "Members can kick offline players."),
    ("p-boop", "Members can make you boop someone."),
    ("p-invite", "Shows a tap-to-invite line for !invite."),
    ("p-autoinvite", "Invites anyone who messages !invite."),
    ("p-extra", "Asks for extra stats after a dungeon."),
    // World tab: turns the riskier features off together.
    ("low-risk", "Stops likely rule breaks. Turning one on by hand ends the mode. No guarantee."),
];

/// The help line for a switch, or `None` when the name has none.
pub fn text(name: &str) -> Option<&'static str> {
    HELP.iter().find(|(switch, _)| *switch == name).map(|(_, line)| *line)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_is_a_short_sentence() {
        for (name, line) in HELP {
            assert!(line.ends_with('.') && line.chars().count() <= 80, "{name}: {line}");
        }
    }

    #[test]
    fn lines_name_what_their_short_labels_mean() {
        let names = [("block-terms", "terminal"), ("block-align", "Arrow Align"), ("block-simon", "Simon Says"), ("block-start", "Simon Says")];
        for (switch, full) in names {
            assert!(text(switch).unwrap().contains(full), "{switch}");
        }
        assert!(text("low-risk").unwrap().contains("by hand ends the mode"));
    }
}
