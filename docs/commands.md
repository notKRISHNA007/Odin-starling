# Odin Port: commands

Every command starts with `/odin`. Type it in chat. If the words do not match a command, the mod replies with the list of commands.

| Command | What it does |
|---|---|
| `/odin` or `/odin menu` | Opens the menu. |
| `/odin hud` | Opens the HUD editor. Tap a box to move it. |
| `/odin hud reset` | Puts the boxes back in the default layout. |
| `/odin toggle <name>` | Turns a HUD box on or off, by its name, such as `health`, `map` or `splits`. Replies with the new state. |
| `/odin way` | Opens the Points tab. |
| `/odin way here` | Saves your spot as a waypoint on this island. |
| `/odin way list` | Lists the saved waypoints on this island. |
| `/odin way remove <n>` | Removes waypoint number `n`. Only waypoints on this island can be removed. |
| `/odin way <x> <y> <z>` | Saves a waypoint at those whole numbers. |
| `/odin way toggle <name>` | Turns a World tab switch on or off: `party`, `mobs`, `secrets`, `doors`, `all-doors`, `ether`, `terracotta`, `mimic` or `spring-box`. |
| `/odin secret add [label]` | Adds a secret point to the room you are in. It goes on the block you clicked, or where you stand. |
| `/odin secret remove` | Removes the nearest point in the room, and says what it removed. |
| `/odin secret clear` | Clears every point in the room you are in. |
| `/odin secret clear all` | Clears every point in every room, including your own. |
| `/odin secret import [file name]` | Loads Odin waypoint packs from the folder that holds `odin_port.txt`. With a file name, loads only that file. Without one, loads every `.json` file with "waypoint" in its name. |
| `/odin sim [name]` | Opens terminal practice. Names: `panes`, `rubix`, `numbers`, `starts`, `select`, `melody`. The name is optional. The `numbers` practice has the real 14 numbers (0.9.7). |
| `/odin prices` | Shows how old the chest price file is. |
| `/odin prices update` | Asks you to load a newer chest price file. |
| `/odin name <text>` | Shows your name on your own screen as `<text>`. `&` codes give colours. |
| `/odin name off` | Shows your own name as it is. |
| `/odin players` | Says whether Hide players is on, its distance, and how many players it sees. |
| `/odin coords [text]` | Sends your coordinates to party chat, with your note if you add one. Works in SkyBlock only. |
| `/odin stop` | Cancels a requeue that is waiting. Before the run ends, it stops the requeue for that run. |
| `/odin pb` | Shows your best times. |
| `/odin paul` | Turns Mayor Paul's +10 on or off in the dungeon score. |
| `/odin where` | Shows whether you are in SkyBlock, your island, zone, floor and lobby, and the sidebar. Useful for bug reports. |
| `/odin room` | Shows what the mod knows about the room you are in, and where you face in it. Useful for bug reports. |
| `/odin doors` | Lists the doors the mod sees, and whether the fairy room is found. Useful for bug reports. |
| `/odin item <30-150>` | Sets the held item size, in percent. |
| `/odin item reset` | Puts the held item size back to 100%. |

## Notes

- `/odin item` only accepts a number from 30 to 150.
- `/odin paul` switches the setting, so run it again to turn it off.
- Odin Port reads a chest price file named `odin_prices.json` from the folder that holds `odin_port.txt`. See [the FAQ](faq.md#chest-prices).
