# T156 Trackpad pointer stays in view on a phone: passed in the Simulator, the real iPhone still to try

Notes until the end of the task:

- App of main b80c93f (has B98). iPhone 18 Pro Simulator, iOS 27.2, Trackpad mode, Resolution Follow window. Test host of
  this worktree at port 28989, debug log, xdotool added to read the Host's pointer.
- Desktop 1280x1024 (bars left and right): upright all four corners at 2x, sideways all four corners at 2x and at the
  largest zoom. Desktop 3200x900 (bars above and below): upright, bottom right and top left at 2x. Each time the
  pointer's tip was in view above the Keyboard toolbar with the Soft keyboard up, showing the keyboard sent no mouse
  packet, and a pull back from the corner moved the Host's pointer at once. No relative packet in the whole run.
- Start: Host pointer put at 100,900 before; after the Stream showed, 640,512 (the middle). 3200x900: 1600,450.
- Seen: turning upright to sideways moved the Host's pointer from 1259,10 to 1279,10: it keeps its part of the picture,
  and the bars are wider sideways.
- lumen's network threads used about 200% CPU in the Simulator (recv called again and again; the Simulator's sockets
  seem to say readable when they are not; not proven). lumen froze when the Test host was removed and the phone turned
  right after; main thread waiting, not explained. Relaunched.
- lumen crashed once after the last step, SIGSEGV at pc 0x1c0093800: the Simulator's crash F81a1 saw.
- pointer-check.sh is for the real iPhone; not run yet (the phone was busy both times).
