# Odin Port: FAQ

## The game is laggy

Version 0.9.7 does much less work while a chest, a terminal or a menu is open. Nobody has measured that on a phone yet. These can help you see what is happening:

- The **FPS/TPS/ping** box (HUD tab) shows frames per second, server ticks per second and ping.
- **Server lag lost** (Solve tab, Floor 7) shows how far the server has fallen behind, in boss timers.

Hiding things you do not need to see (**Hide players**, **Hide dying mobs**, **Hide explosions**, on the More tab) may reduce what your phone draws. This has not been measured on a phone.

## Players are still visible after I turned on Hide players

Type `/odin players`. It says whether Hide players is on, the distance it uses, and how many players it sees. Hide players hides other real players in SkyBlock.

## The solver shows nothing

Stand in that room and type `/odin room`. It tells you what the mod knows about the room and where you face in it. Send that reply with a short note about what you were doing. If a solver shows nothing for 3 seconds, the mod says "layout not recognised" once.

## Map checks are missing

The mod works out the map checks (white, green and red) itself, because a mod cannot read the real map picture. One may be missing. A missed check comes when you walk back to that room. In a big room, you must have seen all of it first.

## Ban risk

Hypixel's [Allowed Modifications](https://support.hypixel.net/hc/en-us/articles/6472550754962) page allows only some kinds of mods and says to assume anything else is disallowed. It names mini-maps as not allowed and calls automation strictly disallowed.

Use Odin Port at your own risk. Read Hypixel's page and decide for yourself what to turn on.

- **Low-risk mode** (World tab) turns off the features most likely to break those rules. It lowers the risk, but it does not remove it.
- **Wrong-click blocking** (the four Block switches on the Solve tab: Block wrong terms, Block wrong Align, Block wrong Simon and Block extra starts) and **Terminal look: Custom** change your clicks. Hypixel does not say that they are allowed. Low-risk mode turns them off.
- **Party actions** and the other Party tab switches are the riskiest part. They send chat and commands for you, so they start off.

## Chest prices

The mod does no networking. To update the chest prices, save <https://lb.odtheking.com/averages/7day> as `odin_prices.json` in the folder that holds `odin_port.txt`. Then type `/odin prices update`, and turn on **Croesus profit** (More tab). The mod has built-in prices too. The newer of the two is used.

## Waypoint packs

Put your Odin pack files in the folder that holds `odin_port.txt`, then type `/odin secret import`. Pack JSON and a saved export string both work. `/odin secret clear all` removes every saved point, including your own.

## A wrong terminal tap was not blocked

Wrong-click blocking on the normal terminal window works by finger and with the MOUSE button since 0.9.7. When the mod is not sure, it lets the tap through. With the MOUSE button, the game does not say which button was pressed, so in Rubix only panes that are already right are blocked. A blocked tap may leave the pane on your pointer until the server next updates the window.

The custom screen ("Terminal look: Custom") is the mod's own screen over the terminal. One tap sends at most one click, and in Rubix only forward taps count. Escape (back) closes the terminal. Both are new in 0.9.7.

## Which features have been tested?

Version 0.9.7 has been tested on a phone. The [changelog](../CHANGELOG.md) lists what changed in each version.

## How do I report a bug?

Stand in the room where the problem happened, type `/odin room`, and send the reply with a short note of what you were doing and what you expected.

Report bugs at <https://github.com/notKRISHNA007/odin-starling/issues>.
