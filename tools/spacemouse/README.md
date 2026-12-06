# 3D mouse companion

Reads a six-axis HID device (3D mouse) and drives the open view of a running BIMopen window
through its MCP server: each motion becomes a `navinput` command (pan, zoom, orbit).

Run BIMopen with `BIMOPEN_MCP=127.0.0.1:7968` (or the MCP server option), then `cargo run --release`
here. On Linux the device's hidraw node must be readable by the user.
