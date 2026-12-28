# Odin Port: getting started

Odin Port is a HUD and dungeon helper for Hypixel SkyBlock. It runs inside Starling 0.9.3 on your phone. It is client-side, so each feature is a switch that you turn on or off.

Odin Port is a native mod. It needs a 64-bit ARM phone, and a connection the first time Starling compiles it.

## Install in Starling

1. Open the `odin_port.smod` file with Starling. It shows up in **Options > Mods**.
2. Tap **Compile**. Starling downloads a library built for your exact Starling. This usually takes seconds, and it needs a connection.
3. Starling restarts with the mod on. After each Starling update, tap **Compile** again.

## First steps

1. Open the menu. There are three ways: the **Odin** button on the pause menu, **Options > Mods > Config**, or the command `/odin`.
2. Every feature is a switch in the menu. Each switch has a short line that says what it does. Some switches start on and some start off; the menu shows which. The two Party tab master switches, **Send party messages** and **Party actions**, start off.
3. To place the HUD boxes, type `/odin hud`, then tap a box to move it. `/odin hud reset` puts them back.
4. Before you turn on anything that changes your clicks or sends chat for you, read [the FAQ](faq.md#ban-risk).

The full list of switches is in [features.md](features.md). The commands are in [commands.md](commands.md).

## License and credit

Odin Port is released under the BSD 3-Clause License. The text is in the `LICENSE` file, and its copyright line is `Copyright (c) 2025, odtheking`.

- **Odin** is the original mod by [odtheking](https://github.com/odtheking/Odin).
- **Starling port** is by [notKRISHNA007](https://github.com/notKRISHNA007).

This port is not affiliated with or endorsed by the Odin author or by Hypixel.
