# T175: live check of B115 on a real Apollo Host

Result: not run; blocked until T173 lands. No product code changed.

## What is to be checked

With lumen's Virtual display setting off for the Host, Apollo's built-in Virtual Display app left running, connect asking for Desktop, resize the window. Expected: black bars, and the line "To get the new shape, close the app and open it again."

## Why not run

- `scripts/apollo-host/tool.sh` gave 69. windows-vm is stopped ("Exited (143)").
- T175 was filed without `--needs apollo`. AGENTS.md lets only a task that holds that tool start the VM.
- `agent-runner device take apollo` was refused (exit 2, "this project uses no device named apollo; it uses: t490").
- I did not add the tag to T175 myself, since that would be giving myself the permission.

## T173

T173 has `needs: apollo` and a note that covers exactly this case, so running it twice adds nothing. When T173 lands, T175 is settled from T173's journal: tick it if this case passed there, run it if that case was left out.

## Found

The tool check problem: a task with `--needs apollo` waits while windows-vm is stopped, because `tool.sh` exits 69 for a stopped VM and nothing starts it. Filed as T176. T173 itself is held up by it, since nothing starts the VM.

## Not verified

The live resize described above, with the reason. Only the offline tests of B115 cover it; they were not run again here.
