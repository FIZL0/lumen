# T48: opening cost of video encryption on the T490

Blocked: the T490 laptop is offline.

## What I did

- Built the release test binary: `cargo test --locked --release -p lumen-proto --test video_encryption --no-run`. It built in about 20 s.
- Tried to reach the laptop with `agent-runner device ssh t490 -- uname -a`. It failed with `ssh: connect to host omarchy-tp port 22: Connection timed out`.
- Checked `tailscale status`. It shows `omarchy-tp ... offline, last seen 2d ago`. The laptop is off or not on the network. This is how F24a's try failed too.
- Released the device. I did not change docs/protocol.md, because there are no T490 numbers to record yet.

## Not verified

- The `opening_cost` numbers on the T490. The laptop is offline, and someone has to turn it on and connect it to Tailscale. After that, a rerun of T48 needs about a minute: build, `device copy` the binary, then run `<binary> --ignored --nocapture opening_cost` over `device ssh t490`.
