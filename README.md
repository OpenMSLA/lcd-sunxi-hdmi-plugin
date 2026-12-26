# LCD Sunxi HDMI Plugin

An LCD adapter plugin for [msla-core](https://github.com/OpenMSLA/msla-core). It sends layer images to an HDMI LCD panel on an Allwinner board through the Linux framebuffer at `/dev/fb0`.

The reference setup is an Orange Pi 3 LTS (sun50i-h6) running Armbian with a 1024x600 HDMI panel, where the kernel exposes it as `/dev/fb0` on top of the `sun4i-drm` driver.

## What it does

On load the plugin wakes the panel through DRM. It reads the driver name from `/sys/class/drm/card0/device/driver`, runs `modetest` to find the connected connector id, and switches that output's DPMS off and then on. After that it opens `/dev/fb0` for reading and writing.

`display_image` opens the image passed by the core, maps `width * height * 4` bytes at the start of the framebuffer, writes every pixel as a 32-bit ARGB value, and flushes the mapping. The gray value comes from the red channel and is copied into R, G and B, with alpha fixed at 255. Color images therefore show up as grayscale.

`clear_display` does nothing, so the last layer stays on screen until the next image arrives.

## Requirements

- A Linux system whose DRM driver is used for the panel, with `/dev/fb0` backed by it. The plugin reads `card0`.
- A 32 bits-per-pixel framebuffer that is writable by the daemon user.
- `modetest` from `libdrm-tests`. It must be on `PATH` for connector lookup and present at `/usr/bin/modetest` for DPMS switching.
- Layer images at the native panel resolution. The plugin has no scaling, cropping, or offset, and writes from pixel 0. An image larger than the framebuffer is truncated at the end.
- No other plugin with the LCD adapter feature. The core refuses to start when it finds more than one, and refuses to start when it finds none.

## Install

Grab the artifact for your target from the releases page and put it in the plugins directory set in `config.toml`:

```toml
[plugins]
path = "plugins"
```

The file name does not matter as long as it ends with `.so`. The plugin reports itself to the core as `ru.andcool.lcd_sunxi_hdmi_plugin`, manifest version 1.

## Build

For a printer build use `cargo-zigbuild`:

```sh
cargo zigbuild --release --target aarch64-unknown-linux-gnu
```

The release workflow runs on `v*` tags and publishes three artifacts: `x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu`, and `aarch64-unknown-linux-gnu.2.17` for older glibc systems. A plain `cargo build --release` on the host is enough for a quick compile check.

The crate requires Rust edition 2024 and pulls `msla-plugin-system` and `plugin-macro` from `msla-core` git. For local work on the core, uncomment the `[patch]` block in `Cargo.toml` and point the two crates at your checkout.

---
**Created by AndcoolSystems under OpenMSLA project, 26 December, 2026**