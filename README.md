

<h3 align = "center">
<img alt="GitHub Workflow Status" src="https://img.shields.io/github/actions/workflow/status/AntonyLeons/ward-rs/rust.yml">
<img alt="Docker Pulls" src="https://img.shields.io/docker/pulls/antonyleons/ward?style=plastic">
</h3>
<h3 align = "center">
    <img src = "images/logo.png" alt = "Logo" width="220" />
</h3>

---

## [Demo](https://status.leons.dev)

### About

Ward is a simple and minimalistic server monitoring tool. Ward supports adaptive design system. Also, it supports dark theme.
It shows only principal information and can be used, if you want to see nice looking dashboard instead looking on bunch of numbers and graphs.
Ward works nice on all popular operating systems, because it uses [sysinfo](https://github.com/GuillaumeGomez/sysinfo).

### Why ward-rs

ward-rs is the newer, faster, lighter Ward.

- 🧠 **Memory**: ~5MB–8MB RAM vs ~130MB–189MB (≈95% less).
- 📦 **Size**: ~6MB–8MB binary vs ~45MB `ward.jar` (smaller Docker image too).
- ⚡ **Startup**: <10ms startup vs ~1.5s–2.5s (100x+ faster).
- 🧊 **CPU idle**: effectively 0% idle CPU (no GC/JVM overhead).

# Quick start

## Docker

* `docker run --restart unless-stopped -it -d --name ward-rs -p 127.0.0.1:4000:4000 -e WARD_PORT=4000 -e WARD_THEME=dark --cap-drop ALL --security-opt no-new-privileges antonyleons/ward-rs:latest`
* Go to localhost:4000 in web browser

Also see the example [docker-compose.yml](https://github.com/AntonyLeons/ward-rs/blob/main/docker-compose.yml) file in the root directory.

The Docker examples publish only to the local machine. For remote viewing, use a trusted network or an authenticated HTTPS reverse proxy. The dashboard and metrics API are public to clients that can reach the service. Container metrics reflect the processes and filesystems visible inside the container. Compose mounts `/:/host:ro`, which lets Ward read accessible host files and includes additional mounted filesystems in storage totals. On OrbStack, Ward uses the Mac root share at `/host/mnt/mac` when available. It counts that share once and excludes its aliases and the VM disk. The OS label comes from the mounted host’s `PRETTY_NAME` when available. CPU, memory, swap and uptime still describe the Linux VM, and the process count reflects the container. Remove the volume for the same isolation as the Docker command above. Run the native binary for host-level visibility.

## Executable

Download the latest release from [here](https://github.com/AntonyLeons/ward-rs/releases/latest)

```console
./ward-rs
```

You can override the listening port via CLI:

```console
./ward-rs --port 4000
```

### macOS note

If you downloaded a release binary (especially from a `.zip`), it may not have execute permissions. Fix with:

```console
chmod +x ./ward-macos-arm64
./ward-macos-arm64 --port 4000
```

If macOS blocks the binary due to quarantine/Gatekeeper, remove the quarantine attribute:

```console
xattr -d com.apple.quarantine ./ward-macos-arm64
```

**All features tested on:** `Windows` `Linux`

<p align = "center">
    <img src = "images/preview.png" alt = "Preview Image" />
    <h6 align = "center">Preview Image</h6>
</p>

---

### Installation

    Build from source

    • Clone the project
    • Run `cargo build --release`
    • The executable will be located in `target/release/ward-rs`

<br>

    Run executable

    1. Build from source as described above, or download a pre-compiled binary
    2. Run `./target/release/ward-rs` or the downloaded executable
    3. Enter localhost:4000 and set up application

<br>

    Build for Docker

    1. Clone the project
    2. docker build --tag ward-rs .
    3. docker run --restart unless-stopped -it -d --name ward-rs -p 127.0.0.1:4000:4000 -e WARD_PORT=4000 -e WARD_THEME=dark --cap-drop ALL --security-opt no-new-privileges ward-rs
    4. Go to localhost:4000 in web browser

### Config

Ward reads `setup.ini` in its working directory at startup. If it is missing or empty and no settings are supplied, open the dashboard, choose your settings and select **Launch**. Anyone who can reach an unconfigured instance can complete setup. Keep it on a trusted network until you save your settings. Only the first successful save is accepted.

The listening port comes from `--port`, then `WARD_PORT`, then the file, then 4000. Supplying **any** listed environment variable replaces the file settings with environment values and defaults for omitted fields, including port 4000. A CLI override applies to the running instance. Changing the port in the setup page takes effect on restart. Update proxy or container mappings if needed.

| Setting         | Env var         | Description                                  | Default |
|-----------------|-----------------|----------------------------------------------|---------|
| serverName      | WARD_NAME       | Name shown in the interface.                 | Ward    |
| port            | WARD_PORT       | Port to listen on.                           | 4000    |
| theme           | WARD_THEME      | Either `light` or `dark`.                    | light   |
| enableFog       | WARD_FOG        | Either `true` or `false`.                    | true    |
| backgroundColor | WARD_BACKGROUND | HexColor for background when fog is disabled | default |

Use ports 1024–65535 and server names of 1–32 characters. Surrounding whitespace is removed and quotes in names are literal. Ward warns about invalid values and uses the default for each affected field. It ignores an invalid CLI port. If the file cannot be read or parsed, Ward starts with defaults or environment settings and leaves the file untouched. Invalid environment values also prevent automatic file replacement. Restart after editing the file. Ward saves by replacing the file atomically, so the containing directory must be writable. In containers, mount a directory rather than a single settings file. Environment settings remain active if persistence fails and Ward logs a warning.

CPU and memory refresh about every second. Process counts, disk capacity and disk usage refresh about every ten seconds. Storage totals cover visible mounted filesystems, excluding overlay, tmpfs, devtmpfs, shm and squashfs. Unix mounts with the same device ID count once. Other platforms use mount paths. Shared storage pools with separate filesystem IDs can still overlap. These totals describe mounted capacity, not physical drive inventory.

For example:

```ini
[setup]
serverName = my-server
theme = dark
port = 8200
enableFog = true
backgroundColor = #303030
```

### Credits

Original Creator: <https://github.com/Rudolf-Barbu/Ward>
<a href="https://www.flaticon.com/free-icons/control-panel" title="control panel icons">Control panel icons created by Freepik - Flaticon</a>
<a href="https://www.flaticon.com/free-icons/processor" title="processor icons">Processor icons created by Those Icons - Flaticon</a>
<a href="https://www.flaticon.com/free-icons/ram" title="ram icons">Ram icons created by srip - Flaticon</a>
<a href="https://www.flaticon.com/free-icons/hard-disk" title="hard disk icons">Hard disk icons created by Freepik - Flaticon</a>
