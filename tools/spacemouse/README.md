<!-- SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev> -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

# 3D mouse companion

Move in the open view of BIMopen with a six-axis 3D mouse: pan and zoom in a plan; pan, zoom and
orbit in 3D.

It is a small program that runs beside BIMopen, not a plugin loaded by it. It reads the device and
sends each motion to the open window.

## What it does

- Reads the six axes of the device: three of translation, three of rotation.
- Sends them to the window you are working in, which moves its open view.
- Follows how far you push: a full push counts as 1, half a push as 0.5.
- Ignores very small motions, so a hand resting on the device does not move the view.

## Use it

1. Plug in the 3D mouse.
2. In BIMopen's options turn on **MCP Server**, which lets programs on your computer talk to the
   window, and note its port. Or start BIMopen with `BIMOPEN_MCP=127.0.0.1:7968`.
3. Open a project and a view.
4. In this folder run:

   ```sh
   cargo run --release
   ```

5. Move the cap. Stop the companion with Ctrl+C.

The companion looks for the window at `127.0.0.1:7968`. If BIMopen uses another port, give the
companion the same address:

```sh
BIMOPEN_MCP=127.0.0.1:<port> cargo run --release
```

On Linux your user must be allowed to read the device (its `hidraw` node).

## Devices

It opens the first HID device it finds with vendor number `256f` or `046d`. It reads motion reports
that carry all six axes together, or translation and rotation apart.

## Limits

- The buttons of the device do nothing.
- Speed, directions and the ignored range are fixed in the code.
- Any device of those two vendors is taken for a 3D mouse. With another one plugged in, the companion
  may open the wrong device, and the view will not move.
- Start BIMopen first: the companion does not wait for the window, nor connect again.
- Its test uses simulated reports, not a real device.

## In the code

| File | Content |
|---|---|
| `src/main.rs` | finding the device, reading its motion, sending it to the window; the test |

It uses the `hidapi` crate for the device and `serde_json` for the messages. Each motion is a
`navinput` command with two lists of three values between -1 and 1: `t` for translation and `r` for
rotation.

## Licence

AGPL-3.0-or-later.
