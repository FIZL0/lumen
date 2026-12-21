# T93: Portrait notice on a live Apollo Host (not run)

Date: 2026-12-21. Status: blocked. The check was not run. Nothing in the product changed.

## Purpose

F60a skipped the live check of the Portrait notice. This task runs it: the Portrait notice in a live
Stream, from a real Apollo Host whose Virtual display driver is not ready. The notice is the line
over the Stream: "Portrait has no tall desktop here: the Host's virtual display driver is not ready.
Check it in Apollo."

## Why it is blocked

Checked on 2026-12-21:
- scripts/apollo-host/tool.sh exits 69: Apollo does not answer.
- The T490 is off the tailnet, last seen 3 days ago. Tailscale ping and ssh both time out.
- T46 (the Apollo test host on the T490, itself waiting for the T490) has never got Apollo's
  serverinfo to answer in scripts/apollo-host/up.sh. There is no installed Apollo to use.
- The desktop's windows-vm is banned, so there is no other Apollo Host.
- A Test host with a rewritten serverinfo was not tried. It would give a synthetic reply, which is
  what this task is meant to replace.

Blocked until T46 lands.

## What the Apollo source says (read only, not run on a Host)

Read from Apollo v0.4.6 source:
- serverinfo's VirtualDisplayDriverReady is `vDisplayDriverStatus == OK` (src/nvhttp.cpp, about
  line 933). It is set only in the answer to a paired Client, and only if that Client has any
  action permission. Otherwise it always says true.
- VirtualDisplayCapable is always true on Windows, so the "cannot make a virtual display" text
  cannot come from Apollo 0.4.6 on Windows.
- The status comes from opening the SudoVDA driver device (src/process.cpp initVDisplayDriver,
  src/platform/windows/virtual_display.cpp openVDisplayDevice). It is tried up to 5 times when
  Apollo loads its apps, and again at launch only if the launch asks for a Virtual display, headless
  mode is on, the app is set to one, or there is no active display.

## How to run it once Apollo is up

Untested plan:
1. Run scripts/apollo-host/up.sh, then Pairing for lumen with scripts/apollo-host/pin.sh. In
   Apollo's web page, check that the Client has action permissions (Host permissions).
2. Baseline: serverinfo over HTTPS with the Client's certificate says VirtualDisplayDriverReady
   true. A Portrait mode Stream shows no Portrait notice.
3. In the VM over ssh as administrator: find "SudoMaker Virtual Display Adapter" with Get-PnpDevice,
   note its InstanceId, and Disable-PnpDevice it. Then restart ApolloService. If disabling fails,
   Apollo may hold the device open, so stop the service first.
4. serverinfo must now say VirtualDisplayDriverReady false. Stop if it does not.
5. In lumen: Virtual display on, Portrait mode set to portrait, start the Desktop app. The Portrait
   notice should show about 6 s once the picture is there, once per Stream, and go at once when the
   window is turned wide. Take a screenshot of it.
6. Put it back: Enable-PnpDevice, restart ApolloService, check that serverinfo says true again,
   then scripts/apollo-host/down.sh.

Note: scripts/app-user.sh cannot do step 5 as it is, since it only reaches the Test host.

## Not verified

- The whole check: the Portrait notice in a live Stream from a real Apollo Host with its driver not
  ready. Why: no Apollo Host is reachable.
- The plan above: it was read from the source only and not tried on a Host.
