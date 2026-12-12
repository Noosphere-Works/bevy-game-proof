## Summary

The first release of the game: a slate square with np's icon, spinning in a window, for macOS, Linux, Windows and the web.

## Changes

- A Bevy game emitted by np new, with its macOS identifier

## Installing

On macOS (Apple silicon, macOS 14 or later), unpack `game-darwin-aarch64.tar.gz` and move the app it holds to Applications. The app is sealed ad hoc, not signed by a registered developer, so macOS refuses a downloaded copy the first time it starts: open System Settings, then Privacy & Security, and choose **Open Anyway**. Each update has a new ad hoc identity, so macOS asks again for every privacy permission the app uses, such as the camera, the microphone or a folder.

On Linux (x86_64, glibc 2.35 or later), install the run-time packages and a Vulkan driver first; on Debian or Ubuntu: `sudo apt install libasound2 libudev1 libwayland-client0 libxkbcommon0 libxkbcommon-x11-0 libx11-6 libx11-xcb1 libxcursor1 libxi6 libxrandr2 libvulkan1 mesa-vulkan-drivers` (Ubuntu 24.04 names `libasound2` `libasound2t64`; a GPU vendor's own Vulkan driver serves as well as `mesa-vulkan-drivers`). Then unpack the app into `~/.local` with `tar -xzf game-linux-x86_64.tar.gz -C ~/.local`. Its launcher entry starts the bare command, so `~/.local/bin` must be on the session's `PATH`.

On Windows (x86_64, Windows 10 or 11), unpack `game-windows-x86_64.tar.gz`: File Explorer opens it on Windows 11, or run `tar -xzf game-windows-x86_64.tar.gz` in a terminal. Start `bin\game.exe` from the unpacked folder, which holds the assets beside it. The app is not signed, so SmartScreen may stop its first start: choose **More info**, then **Run anyway**. It needs a graphics driver with DirectX 12 or Vulkan.

On the web, `game-web.tar.gz` is a static site: unpack it and serve the folder from any web server that sends `.wasm` files as `application/wasm`. `np deploy game@0.1.1` deploys this release's site.

## Validation

- `np check --repo` passed on macOS when the project was created.
- The Linux dev workflow builds, lints and tests the game on Linux.

## Previous Release

None
