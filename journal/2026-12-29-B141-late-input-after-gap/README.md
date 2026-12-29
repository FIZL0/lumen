# B141: key presses and clicks after a gap in the link

Date: 2026-12-29. Branch `task/B141`.

Result: fixed, in lumen's own part (ENet's resend). A Wi-Fi that itself holds packets lumen has already sent (B134's
finding) is not changed by this.

## Question

Task B141: key presses and clicks lost in a short gap reach the Host late. ENet's resend wait doubles, and each
channel is delivered in order, so input waits behind the lost packet. Not measured before for input.

## Reproduced

New test: `keys_and_clicks_made_in_a_gap_reach_the_host_once_in_order_and_soon_after_it` in
`crates/lumen-proto/tests/control_gap.rs`. A key and a mouse button are pressed as the link goes down, and let go halfway
through the gap. Gaps of 1.0, 1.25 and 1.5 s. The input must reach the mock Host once, in order, within 200 ms after the
link is back. The test then waits 1 s more for doubles.

Before the fix, on main's code, the test failed in 5 of 5 runs. Order and count were already right. Only the time was
wrong. Waits per run, for the 1.0, 1.25 and 1.5 s gaps, in ms:

- 530 / 248 / 30
- 497 / 250 / 2001
- 500 / 251 / 1997
- 500 / 249 / 28
- 497 / 24 / 1055

## After the fix

The test passes 5 of 5 runs, and 5 of 5 more beside 32 busy loops on 16 cores. Waits in 3 more runs, ms:
98 / 25 / 101, 102 / 52 / 29, 97 / 24 / 100. About 100 ms is the time to the next ping, whose acknowledgement shows the
loss.

All of `cargo test -p lumen-proto` passes.

## The fix

`crates/lumen-proto/src/resend.rs`, `ResendSocket`, sits between ENet and the UDP socket. It is wired in `control.rs`
(one line).

- It keeps a copy of each reliable command until it is acknowledged.
- An acknowledgement carries the time lumen sent what it is for. Anything sent 50 ms or more before that and not
  acknowledged is lost, and goes out again once.
- Unsequenced mouse moves are not sent again.
- The header gets the current ENet time, because ENet takes the round trip from it.
- It works for any loss, not only after a gap.
- Frame requests (`link_gap.rs`) are left as they are. `link_gap.rs` was named in the task but needed no change.

## Why not other ways

- The ENet crate (rusty_enet) has no setting for the resend wait.
- A fresh channel, as in B134, would break the order and could double input.

## Why B38a's check missed it

B38a measured the time of video frames, from first packet to screen, on a link with no gap. It never measured input, so
it could not see this. B134 saw the mechanism but moved only frame requests.

## Real Host

Also run against a real Sunshine (the Test host, debug log): `scripts/test-host/input-live.sh` with a throwaway edit of
`crates/lumen-proto/examples/input_live.rs` (not committed) that puts a relay in front of the Control stream and drops
everything both ways for 1.5 s while 10 of the 16 input packets are sent.

- With the fix (1 run): the Host logged the packets lost in the gap within 2 ms after the link was back. All 16 came
  once, in order and with the right values (the script's own verdict: OK).
- Without `ResendSocket` (3 runs): touch, sent after the gap, was logged before older input, and the script's verdict
  failed on the order. The 11th packet came 1.04, 1.04 and 0.50 s after the link was back. How late the very last one
  was is not kept: the Host's log went with its container.

The Test host container was removed after the runs.

## Spec review

Nothing missing. Two small points fixed: the test's allowance for a busy machine no longer counts a stall after the
packet came, and a comment in `resend.rs` claimed too much. It also noted that old frame requests go out again too: the
ENet resend did that already, only later.

## Not verified

- A real Wi-Fi roam with a person typing.
- Apollo.
- Systems other than Linux. The code has no platform parts.
