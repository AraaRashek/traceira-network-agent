# Traceira Network Agent

The agent runs on a host inside your network and opens one outbound TLS connection to Traceira, directly or through an HTTP proxy. It relays TCP connections and can check which hosts and ports are reachable. It enforces the IPv4 ranges and TCP ports you configure locally and records connection and discovery outcomes in local JSON logs. The agent requires no inbound firewall rule and can run without administrator privileges.

## Build

Build with Cargo and a C compiler. `rust-toolchain.toml` pins the Rust version.

```sh
cargo build --release --locked
cargo test --locked
```

The executable is `target/release/traceira-agent` (`traceira-agent.exe` on Windows).

## Configure and run

Use the gateway, agent ID, and token provided by Traceira. Keep the token in a file readable only by the agent and its administrators. The following example permits TCP port 443 within a single IPv4 subnet.

```toml
gateway = "agent.example.net:443"
agent_id = "replace-with-agent-id"
token_file = "/etc/traceira-agent/token"
allow = ["10.20.0.0/24"]
allow_ports = [443]
```

Keep your live configuration, token file, and agent logs outside this checkout. Set `token_file` to the actual path and use single quotes for Windows paths. Set `proxy` to `host:port` if needed. The `allow_ports` setting is optional. When omitted, the agent permits all TCP ports in the configured ranges.

```sh
./target/release/traceira-agent check --config /path/to/config.toml
./target/release/traceira-agent run --config /path/to/config.toml
```

`check` validates the configuration and tries the gateway once. `run` keeps the link open and reconnects if it drops. The service files and installer templates are available in `install/`.

## Verify a release

Use `release.pub` from the matching release tag. On a system with OpenSSL and GNU coreutils, verify the signature, then check that each release file you downloaded is reported as `OK`.

```sh
base64 --decode SHA256SUMS.sig > SHA256SUMS.der
openssl dgst -sha256 -verify release.pub -signature SHA256SUMS.der SHA256SUMS
sha256sum --check --ignore-missing SHA256SUMS
```

## License

MIT. See [LICENSE](LICENSE).
