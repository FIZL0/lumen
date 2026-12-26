# UI lab

The UI lab runs lumen's own app window against Fake Hosts. A Fake Host is a pretend Sunshine or Apollo computer that
lumen runs itself, so you can try the Host list, pairing, a Stream, Settings and the Edge menu with no real Host.
It is not the Test host, which is a real Sunshine in a container. See GLOSSARY.md for UI lab, Fake Host and Phone layout.

## Start it

    lumen --lab

Desktop builds only. The lab opens a second window, the Lab window, next to the app window.

## Where its files are

On Linux the lab keeps everything in `~/.config/lumen-lab`:

- `lab.toml`: the Fake Hosts, with their name, kind, On, paired and slow-link settings.
- `app/`: the app's config dir, for the lab only.
- `hosts/<uniqueid>/`: each Fake Host's certificate.
- `pictures/`: window pictures saved by File a task.

On Windows the same four entries are in `%APPDATA%\lumen-lab\config`, on macOS in
`~/Library/Application Support/lumen-lab`.

The lab never reads or writes the person's lumen.toml. Its saved Hosts are its own, in `app/`.

## The Lab window

- Layout: switch between Phone and Desktop.
- Fake Hosts: each one has On, Slow link, Unpair all (the Fake Host forgets every Client it paired with, as Unpair
  all on a real Host's page does) and Remove (also takes it out of the lab's saved Hosts). It shows how many Clients
  it paired with, and while a Stream runs, how many frames it sent.
- While a pairing waits at a Fake Host: "Pairing waits: type the PIN at this Host", a PIN box with Type, and
  "Type lumen's PIN", which types the PIN lumen shows.
- Apollo Fake Hosts: a passphrase box and Make one-time PIN; the one-time PIN and its passphrase then show for 3 minutes.
- Add fake Host: a name, Sunshine or Apollo, On, Paired already, and Slow link.
- File a task: Bug, Feature or Tidy-up, and the text. See below.

## Pair a Fake Host

- With the PIN: press Pair on the Fake Host in lumen. lumen shows a PIN and the Fake Host waits, as a real one waits
  for you at its web page. Press "Type lumen's PIN" in the Lab window (or type the PIN and press Type). Cancel on
  lumen's sheet ends the wait.
- Apollo's one-time PIN: in the Lab window type a passphrase of 4 or more characters and press Make one-time PIN. In
  lumen, press Pair, then "Nobody there? Use Apollo's one-time PIN", and enter that PIN and passphrase.

To skip pairing, tick Paired already when you add the Fake Host.

## Phone layout

- The window is 393 x 852 points, the iPhone 16 size, and it does not resize.
- The iPhone safe areas are kept clear: 59 points at the top and 34 at the bottom.
- The mouse acts as one finger.
- The phone-only parts are on: touch as trackpad, the keyboard toolbar and the Edge menu.
- Drag in from the left edge with the mouse to open the Edge menu.
- The one-time Prefix hint, which names the Key combo prefix, does not show, and is not used up.
- An Apollo Fake Host's Stream takes the window's shape, as on a phone held upright. A Sunshine Fake Host's Stream is
  asked for at 852 x 480 and is not turned upright: only Apollo with a Virtual display makes a tall desktop.

## Slow link

Slow link makes the Fake Host slower. Its replies take 400 ms, it sends at most 15 frames a second, and one frame in 4
is lost. Use it to see how lumen copes with a poor connection.

## File a task

File a task takes a picture of the app window, then files a task into the plan of this repo (Bug is B, Feature is F,
Tidy-up is C). It runs:

    agent-runner plan add <B|F|C> "<text> (filed from the UI lab, lumen --lab: <layout> layout, <screen> screen, window <w>x<h>; picture of the screen: <path>). Check: …"

The Lab window says what agent-runner answered, or why filing failed.

- The repo is the one the binary was built from. Set `LUMEN_LAB_REPO` to name another.
- The runner is `LUMEN_LAB_AGENT_RUNNER`, or `agent-runner` on PATH.
- The picture is a PNG of the app window, saved under `pictures/` in the lab folder.

## Limits

- The Fake Host sends no sound. It answers no Apollo Host commands and no clipboard requests.
- The test pattern is sent at the size and frame rate lumen asks for. Each side is rounded up to a multiple of 16 pixels, so a Stream can still show a thin letterbox edge. For an Apollo Fake Host with a Virtual display in the Phone layout, lumen asks for 392 x 852 and gets 400 x 864.
- Only platform behaviour still asks the build, not the layout, whether it is a phone (keep awake, the platform soft
  keyboard, the system theme). In the Phone layout it acts as on the desktop.
- Discovery probes only the saved and Fake Host addresses. There is no mDNS and no Tailscale.
- The fixed-size phone window was checked in sway only. A tiling window manager may still tile it.
- Windows and macOS: opened in both layouts, and the lab's tests pass, on GitHub's CI machines (T140). Run it again with
  `gh workflow run ci.yml -R FIZL0/lumen --ref main -f lab_only=true`. The Windows build was clicked through under Wine
  only, where one lab test hangs at its end, as the test's own runtime has no time limit. lumen itself quits within
  about 2 s (B89).
- File a task was run for real once (T155), into a throwaway project with `LUMEN_LAB_REPO`.

Details and the live check are in journal/2026-12-25-F79-ui-lab/README.md. The Windows and macOS runs are in journal/2026-12-25-T140-lab-windows-macos/README.md.
