# T167: Wake with a computer that sleeps: a virtual one passes, no real one reached

Date: 2026-12-28. Branch `task/T167`. Follow-up to T161, whose check with a real sleeping computer was skipped.

Result: all 13 checks passed on the final run of `scripts/wake-vm-check.sh`. The computer there is a virtual machine
that really suspends to RAM and resumes. No real computer was checked. No product code changed.

![The row online after the Wake, with nothing pressed](row-online-after-wake.png)

## What was done

`scripts/wake-vm-check.sh` starts lumen with `scripts/app-user.sh`, then starts a virtual machine (QEMU/KVM in a
container, `scripts/wake-check/vm/`) with Linux and the Test host's system and state, so the Pairing holds. The
machine's network card has the saved MAC. QEMU's cards have no Wake-on-LAN, so `scripts/wake-check/vm_card.py` looks
for the magic packet and tells QEMU to wake the machine. The Host in the machine is frozen during a suspend and goes on
from where it was. It is not stopped and started, as in `scripts/wake-check.sh`.

The checks, in short:

- The MAC saved at Connect is the computer's own.
- The row is Offline while the computer sleeps.
- The magic packet reached the card.
- The computer wakes, and its operating system goes on.
- The row turns online with nothing pressed.
- A Stream starts after the wake.
- The same again after the computer slept during a Stream.

## What failed on the way

- On QEMU's q35 board only the first suspend worked. Each later one resumed within 0.15 s, and QEMU never suspended.
  The same happened on Ubuntu 24.04's QEMU and on 10.2.1. It happened with no lumen involved too: four suspends in a
  row by hand.
- The older pc board with an e1000 card suspends every time, so the script uses that board (`scripts/wake-check/vm/run.sh`).
- `vm_card.py` first asked for one wake per packet. lumen sends 14, to several ports. It now asks once per sleep, as a
  card does. This was not the cause.

## Machines tried

- The T490, the Steam Deck and the work laptop: ssh timed out on two or more tries each. Tailscale last saw
  them 10 days, 1 day and 4 days before.
- The omarchy-corsairai desktop (it runs other projects' agents) and the TrueNAS NAS (it serves
  the home's apps and virtual machines all the time): reachable, but not put to sleep, as that would stop them.
- The MacBook Air is on this LAN. It was seen asleep (it answers ping over Wi-Fi but not ssh), and once briefly awake
  with the lid closed. The mac shared tool was never free, since it needs the lid open and unlocked. So nothing ran on
  the Mac, and no magic packet was sent to it.

The follow-up for the Mac is plan task T174.

## Not verified

- The task's own check, a real sleeping computer woken by Wake. T174 is to do it with the MacBook Air.
- A physical network card and firmware that sleep and wake. The magic packet is handled by `vm_card.py`, not by a card.
- Wake from Host details.
- macOS, Windows, iOS and Android Clients.
