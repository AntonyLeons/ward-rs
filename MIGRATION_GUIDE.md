# Migrating Ward to Rust

Replace the Java service with the Rust executable for your platform. The local Cargo build produces `target/release/ward-rs` or `ward-rs.exe`. Published binaries include the platform in their names.

## Existing installations

1. Back up `setup.ini` and start Ward from the directory containing it. Check the [configuration table](README.md#config) for accepted values. Remove enclosing quotes from manually quoted settings. Quotes in server names are now literal.
2. Choose a port between 1024 and 65535. A CLI flag such as `./ward-rs --port 8080` takes priority. Without environment settings, Ward uses the saved port or 4000.
3. Supplying any of `WARD_NAME`, `WARD_THEME`, `WARD_PORT`, `WARD_FOG` or `WARD_BACKGROUND` regenerates the configuration with defaults for unspecified settings. Invalid settings produce warnings and fall back to defaults per field. Ward skips automatic file replacement if an environment value is invalid or the file cannot be read or parsed.
4. With an empty or missing file and no environment settings, complete first-run setup directly in your browser. Restart after changing the listening port or editing the file.

## Docker

See [docker-compose.yml](docker-compose.yml) for local publishing without extra capabilities. Compose mounts the host root read-only at `/host`. Remove this volume if Ward should have no access to host files. On OrbStack, Ward reports the Mac root share as a single disk when available. The OS label identifies OrbStack, and the process count reflects the container. Use the native binary for host metrics. For file persistence, mount a writable directory at `/app` and ensure the container user can replace files there. Environment settings override that file at startup.

## Dashboard access

Anyone who can reach an unconfigured instance can complete the first save. Keep dashboard and API access on a trusted network or behind an authenticated HTTPS proxy.
