last read: 2026-12-20T02:00Z (control messages and answers up to 2026-12-18T17:05Z logged)

# Person ledger: lumen

## Entries

### 2026-12-10T18:06:48Z — control session
- Said: wants a watcher that notes what they say here and compares it with how agent-runner works. Wants a goal to build the app in Rust, quick, for computer and mobile connections, with a virtual environment to connect to; the iPhone 15 from other repos may be used remotely. Track everything they say to the runner and every Needs-you answer.
- Asked of the runner: watcher, build goal, test host, iPhone use, tracking.
- Runner did: filed watcher W1 (every 2 h: R4, R5), queued ~20 tasks (settled record: T2, T3, T4). Since then T1, T2, T5, F9, F15, R4 merged.
- Needs-you answers: none. No new messages since the previous pass.

### 2026-12-10T20:47:07Z — control session
- Said: runner feedback with 3 screenshots. (1) Research tasks that "ship changes" (parked for a person) are far too verbose and should be simpler. (2) Those should be queued automatically when the runner is not in review mode. (3) A "check by hand" item gives no hint of what it is before clicking. (4) Both "fix it" prompts are incomprehensible. (5) Asks why the runner asks these things at all: implemented work should attempt fixes itself, and any ask must be understandable. Wants a recommendation on how to stop these coming up and what the remaining ones should say, shown as a concept before anything is queued.
- Asked of the runner: concept showing fewer asks and plainer wording (no queuing until approved).
- Runner did: filed and ran K2 concept (3 options, recommends B: runner settles first) at 17:10-17:13 local, about 25 minutes after the message; no tasks queued, build F18 waits for a pick. Run page copy failed once (one-shot publish hit max turns 6). (Improvements 5-8 still stand.)
- Needs-you answers: none.

### 2026-12-11T00:03Z (19:10 local) — Needs-you answer on K2 concept (F18)
- Answered: "B. The runner handles it first, then asks in plain words" (recommended option).
- Asked of the runner: build option B.
- Runner did: F18 started 19:28 local (18 min after the answer) and closed in 0 minutes: it could not file the build itself and recorded it as four agent-runner tasks.

### 2026-12-11T00:27:52Z — F18 chat session (opened from the F18 Needs-you card)
- Said: "you can ssh rycs and queue them" (after the F18 session asked for OK to open 4 GitHub issues on agent-runner's public repo).
- Asked of the runner: queue the four fewer-asks tasks directly on the machine rycs, not through GitHub issues.
- Runner did: queued F744-F747 in agent-runner's plan on rycs (research-diff auto-queue, self-handled checks not asked, plain skipped-check cards, group by-hand checks by device). Nothing built in lumen.

### 2026-12-11T16:37Z — Needs-you answer (research docs)
- Answered: "Should lumen's research tasks merge the docs they write (docs/*.md) without asking, by adding docs/*.md to [run] findings in lumen's runner.toml?" — "Yes, merge research docs, queued C1".
- Asked of the runner: let research tasks write docs/*.md without being parked.
- Runner did: C1 added `findings = ["docs/*.md", ...]` to runner.toml (done). This ledger now lives in the repo at docs/person-ledger.md, as R16 asks; earlier passes kept it outside the repo.
- Note: this is the third time the person had to say it (R1/R2 parked, "should be auto-queued", then this question): see improvement 16.

### 2026-12-11 — Needs-you answer on T12 (ledger stamp retry)
- Answered the DECIDE "Agents can't update lumen's person ledger outside the repo; how should that be fixed?": move the ledger into the repo at docs/person-ledger.md (the repo is private), bring over what the R4-R15 journals and the old ledger in the runner folder hold, and add three runner improvements.
- Asked of the runner: one ledger in the repo; record improvements 18-20.
- Runner did: R16 had already moved the ledger here and carried over every entry and improvement 1-17 from the old file; T12 logged this answer and added 18-20. The old copy in the runner folder is no longer updated; this file is the one to read.

### 2026-12-11T19:37Z (14:37 local) — control session
- Said: "where is lumen at? can i use it yet"
- Asked of the runner: a status answer.
- Runner did: the control session answered from the plan; nothing queued.
- Needs-you answers: none.

### 2026-12-11T19:50Z (14:50 local) — control session
- Said: "stop testing the windows app it takes up too much of my pc"
- Asked of the runner: no more live checks against the Windows VM.
- Runner did: D4 (15:04 local) added the no-windows-vm rule to AGENTS.md and marked the docs person-run only. T26 had already finished its VM run at 14:59 local, so one run overlapped the message.

### 2026-12-11T19:52Z (14:52 local) — control session
- Said: with a screenshot of the F19 concept card (a long task title, a repeated grey summary, three options with truncated one-line descriptions): "should the runner change how decisions are listed? this choice is kind of overwhelming. look at the wall of text"
- Asked of the runner: a view on, and probably a fix for, how a Choose card lists a decision.
- Runner did: answered in the control session (see its reply); no task queued by this watcher.
- Needs-you answers: none.

### 2026-12-14T12:18Z (local 12:18) — Needs-you answers T4a, T11, K1
- Answered: T4a "Done" (the `sudo ufw` commands), T11 "Done" (MacBook Air awake), K1 pick "A · Quiet stream" (recommended).
- Asked of the runner: carry on with each.
- Runner did: T4a and T11 reopened within seconds; T11 ran GPU tests on the MacBook Air (9/9) and merged 2 min later. K1 approved.
- Note: the run sat idle from 04:49 to 12:17 local waiting on these; T11 was "wake the MacBook", something a retry could have done.

### 2026-12-14T17:11Z (12:11 local) — control session
- Said: "what stopped it, what should we fix in agent runner. why are there 14 needs me, are they actually necessary?"
- Asked of the runner: why the run is idle, what to fix in agent-runner, whether the 14 cards are needed.
- Runner did: answered (about 5 real: GitHub billing, two `sudo ufw` commands, screens pick, MacBook wake, by-hand list; 9 should not be cards) and offered a cut.

### 2026-12-14T17:14Z — Needs-you answer on "cut 14 to 5"
- Answered: "Yes, cut it to the 5 real ones".
- Runner did: confirmed six "Left behind" notes and the macOS CI check, shelved T38 and T39 (Windows VM checks), queued seven agent-runner tasks on rycs (F791-F795, B1142, B1143 and the offline-machine retry). Needs you went 14 to 5.

### 2026-12-14T17:19Z — control session
- Said: "i also dont like how theres 77 checks to run by hand, thats overwhelming. should we do something different like use X feature or try Y i dont know"
- Runner did: read all 77, grouped them (iPhone ~20, Apollo ~15, audio ~6, stale ~10, Android ~13), recommended prune, register the iPhone rig, Apollo on the T490, audio by recording.

### 2026-12-14T17:20Z — control session
- Said: "yes and how will this be prevented again by the agent-runner"
- Runner did: queued T44 (prune), T45 (iPhone tool), T46 (Apollo on T490), T47 (audio by recording) in lumen, plus agent-runner F794, F798 (setup task when 3+ checks skip for one missing thing) and F799 (stale checks drop after a merge).
- Needs-you answers: none other.

### 2026-12-15T17:34Z (12:34 local) — control session, IPA and UI
- Said, in order: "give me the ipa so i can test"; "taildrop it to me"; "send it to my other iphone"; "i don't need it signed for future reference and i usually will want it taildropped to that phone"; "ok so it doesn't discover my devices like moonlight does. and UI is horrific" (with a screenshot); "make a concept of the ui and i'll approve. make it a lab concept so i can ask for live changes"; "the lab should work anywhere. it's supposed to be generic. queue fixes on agentlab if necessary".
- Asked of the runner: an unsigned IPA Taildropped to iphone192 (standing preference); fix host discovery; a UI concept as a lab page with live chat; make the lab generic.
- Runner did: built a signed IPA and sent it to the 15 Pro, wrongly said it would only install there, then sent to iphone192 after the person corrected the target (three messages to get the standing preference). Saved the preference to memory. Queued the discovery fix and moved the Tailscale-on-phone task up. Built concept K3 (three phone mock-ups) by hand in a lab page, queued agent-lab F30 and agent-runner F811 for the lab gaps (page must be a git repo, lumen concepts open in the lab).
- Needs-you answers: K3 at 17:45Z: "B" (grouped list). Built as F55 (Phone UI as a grouped list), merged.

### 2026-12-16T10:34Z (05:34 local) — control sessions, new IPA and "is the goal working?"
- Said: "build and send me new ipa" (session "Build and send IPA"). Then, in session "Goal to improve lumen": "so at the start of this i asked for a watcher or goal that made this app good right"; "so did any of the agents use it or try to use it? how come the viewer is completely sideways? find the original prompt i asked to make this moonlight fork and see if we need an agent runner fix" (with a phone screenshot of the sideways viewer).
- Asked of the runner: a new IPA (the standing unsigned-Taildrop preference); whether the watcher or goal asked for on 2026-12-10 improves the app at all; why the viewer shows sideways; whether the original prompt reveals a runner gap.
- Runner did: the replies are not in this ledger yet. B25 ("Follow device on a phone keeps a wide Host's desktop upright") had merged earlier. Watcher W1 only keeps this ledger (R4 to R28), which never touches product quality.
- Needs-you answers: none since 2026-12-15T17:45Z.


### 2026-12-16T15:31Z (10:31 local) — control session "Goal to improve lumen"
- Said: "Yes: add both to lumen's runner-improvements ledger", then "go ahead and add the goal and fix now" (answering the control session's two offers: ledger items 33 and 34, and a standing product goal plus the sideways fix).
- Asked of the runner: log both gaps here; create the standing goal and the fix.
- Runner did: items 33 and 34 below. W2 (a timer watcher comparing the app with the README goals) exists and queued R34 on 2026-12-17T15:43 (R34 queued T72, the Windows/macOS compile check).
- Needs-you answers: none.

### 2026-12-17T19:36Z (14:36 local) — control session "iPhone build + progress"
- Said: "has lumen got better? taildrop me a new build"; two minutes later: "i connected and the screen went black on both devices" (iPhone and the Host).
- Asked of the runner: a progress answer, a new build sent by Taildrop, and (implicitly) a fix for the black screen.
- Runner did: the replies are not in the control transcript read here. Run log shows B31 (fresh iOS install showed no Hosts) merged 16:11 local, with the phone check left for a person because WebDriverAgent's certificate is revoked. No task for the black screen was seen in the run log by 21:30Z.
- Needs-you answers: none.

### 2026-12-17T21:26Z (16:26 local) — control session "macOS build question"
- Said: "is there a macos build of this?"
- Asked of the runner: whether a macOS build exists.
- Runner did: T72 (macOS cross-compile check, merged 16:15 local) is the only macOS item; no macOS app bundle is delivered. The reply is not in the ledger sources.
- Needs-you answers: none.

### 2026-12-17T21:47Z (16:47 local) and 2026-12-18T02:42Z — control session "macOS build question" (continued)
- Said: "wouldnt it be a dmg installer with the .app drag". Five hours later, an answer to the control session's offer: "Yes, add an unsigned macOS .dmg build to CI".
- Asked of the runner: a macOS .dmg with the .app to drag to Applications, built in CI.
- Runner did: F58 (macos-dmg CI job and scripts/macos-dmg.sh, unsigned .app in a .dmg, README Gatekeeper note) finished 17:27 local on 2026-12-17, before the "Yes" arrived at 21:42 local; workflow run and Mac launch left for a person. So the "Yes" confirmed work already done.
- Needs-you answers: none.
- Related, no new person words: B35 (iPhone black screen) was queued after R36 saw the 19:36Z report, and finished 17:58 local: the cause was the Host's stream-display prep script, not lumen; it waits on the person's choice to change that script.

### 2026-12-18T17:05Z (12:05 local) — control session "macOS build question" (continued)
- Said: "Yes, build the .dmg on the MacBook Air" (answer to the control session's offer after GitHub CI was found blocked on billing).
- Asked of the runner: build the unsigned macOS .dmg on the MacBook Air instead of in CI.
- Runner did: control session first tried `plan edit F58`, found F58 already landed, then queued T86 (build on the Mac, copy the .dmg back, screenshot of the Host list). T86 has waited since: the MacBook Air does not answer ssh (asleep or off the network), about 2830 min by 2026-12-20.
- Needs-you answers: none.

## Needs you, still open (no answer yet)
- None. (R1 and R2 were parked on 2026-12-10 for touching docs/*.md; since C1 their work is merged.)

## Runner improvements
1. One message with five asks has no per-ask receipt: write "your words -> task id / not filed: why" to the run page. The iPhone ask has no visible task.
2. No command to name a device or login owned by a sibling repo (e.g. `--device iphone15`).
3. Tracking the person's words needed a hand-made watcher: a built-in `agent-runner ledger` would do it.
4. A watcher can write outside the repo only in some sessions (R4 was fenced from this path; R5 was not): make the watcher output path consistent.
5. (new) Research tasks R1 and R2 were created to write docs/protocol.md and docs/features.md, yet the research fence only allows plan/, journal/, docs/research/, research/. Both did the natural thing and were parked for a person. The task brief or `plan add R` should tell the session the allowed paths up front, or the fence should list docs/ when the task text names a docs file; otherwise every research task is a person-wait.
6. (new) Two parked research tasks wait for a person with no Needs-you line sent as a notification; the run is idle meanwhile (14:09 to 15:08). A reminder or auto-queue-as-task default after some hours would avoid a stalled queue.
7. (new, person asked) Parked research tasks (wip diff outside the fence) should default to auto-queue-as-task unless in review mode; the person has now asked for this directly. Same as 5/6.
9. (new) A lumen task that must change agent-runner itself had no path: F18 asked to open public GitHub issues, and the person had to say "you can ssh rycs and queue them". Teach `guide` and the brief that agent-runner tasks are queued with `plan add` over ssh on the runner host, so the session does it without asking.
10. (new) After the person picked B at 19:10 the build task F18 waited ~18 min and produced no code, only follow-up filing; the card should say up front where an approved build lands (another repo), so it does not look like a lumen build.
11. (new, this run) A watcher cannot update /home/ryha/runs/lumen/person-ledger.md: the git fence refuses edits outside the worktree (same as item 4). This pass's ledger is at journal/2026-12-10-R8-person-ledger/person-ledger.md; make the ledger path part of the watcher's allowed paths.
12. (new, person asked) Needs-you lines for CONFIRM and fix-it are unreadable out of context: show a one-line what/why title before opening, and write fix-it asks in plain outcome words. Runner should try its own fix first.
13. (new) K2's run page copy failed: 'one-shot publish failed: Reached max turns (6)'. Publish should retry or raise the turn limit, so a concept always reaches the person.
14. (new) The concept K2 waits for a pick with no stated Needs-you line seen in run.log; the person must find it. Log a notification when a concept is published.

15. (new, this pass) The ledger path was writable again for R9 although R8 found it fenced (item 4/11): the fence differs per session. Make it consistent.
16. (new) When a research task's diff is parked only because it touches a path its own task text names (docs/protocol.md), the runner should settle it from `[run] findings` or ask once per project and remember. The person was asked the same kind of question after R1/R2 had already been parked, queued C1, then R1/R2 merged. Ask at the first parked diff, not after several.
17. (new) Ledger home: the runner's research fence made the ledger drift between the runner folder and the journal for six passes. Now that docs/*.md is a finding path it is in the repo; `guide` should name one canonical place for a watcher's file.
18. (new, person asked) A task blocked by how a control session set something up (here the watcher W1 writing to a path outside the repo) should go back to that control session to fix, not to the person.
19. (new, person asked) A skipped check should not spawn follow-up after follow-up retrying the same impossible step: R12 -> T9 -> T12 each retried the fenced ledger edit. When a follow-up would retry a step that failed for the same reason, the runner should stop and route it once (see 18) instead.
20. (new, person asked) An agent with an obvious recommended fix should apply it instead of asking: T12 asked a DECIDE whose answer was the fix it had itself suggested (move the ledger into the repo).
21. (new, person asked) A Choose card's title should be one short line ("Pick the in-stream controls for lumen"), not the whole task text; the same text then repeats in grey below it. Show it once, and cap it at about two lines.
22. (new, person asked) Option rows are cut to one line ("Nothing is drawn over the desktop. On a desktop, hold the prefix for half ..."), so the choice cannot be made from the card. Give each option a plain one-sentence summary written to fit, and put the long text behind "Press for details".
24. (new) 14 Needs-you cards and 77 by-hand checks built up with no one told: the person found out only by looking, then had to ask twice. The runner should push a line when Needs you passes about 5 or by-hand passes about 15, with the cause. Covered by agent-runner F793, F794, F798, F799 (queued 2026-12-14); watch that they land.
25. (new) The run idled 04:49 to 12:17 local waiting for "Done" on two sudo/wake cards. Where only a retry is needed (MacBook asleep), the runner should retry by itself (agent-runner offline-retry task queued 2026-12-14).
26. (new) A person-run `sudo` ask (T4a) cannot be removed by the runner but can be grouped: one card with the exact two commands, plus a push, so it is not left for hours.
23. (new, person asked) A person's "stop doing X" (the Windows VM) reached the runner only as a rule after a task had already used the VM. The control session should write the rule to AGENTS.md at once, and the runner should refuse a queued task whose check names a stopped resource.
27. (new) "Give me the ipa" took four messages (sign or not, which phone, taildrop): the runner built signed, sent to the wrong phone, and asserted the wrong profile coverage. A per-project "deliver build" default (unsigned, Taildrop to a named device) read from memory or runner.toml would settle it in zero messages; the person has said it is a standing preference.
28. (new) The lab was not usable for a lumen concept without hand setup (page not a git repo, adapter written by hand, run by hand on the control host). The concept flow should open any concept in the lab by default; agent-lab F30 and agent-runner F811 are queued, watch that they land.
29. (new) A concept page reached the person as a Tailscale URL plus a push, but "B" came back as a bare one-letter reply; the control session had to map it to K3. Concept cards should carry the id into the reply (buttons) so a bare letter is never ambiguous.
30. (new, person asked) The 2026-12-10 ask was a watcher or goal that makes the app good, but the only watcher (W1) logs this ledger; no agent works from a product-quality goal, so the person had to ask on 2026-12-16 whether any agent used it. `watch`/goal setup should echo back what the watcher will and will not do, and a goal with a product aim ("make lumen good") should become a recurring task that tests the built app (build, run, screenshot) and files bugs.
31. (new) A phone viewer that is sideways reached the person's own device before any check caught it. Rotation/orientation of the viewer on a phone has no check the runner can run; add a screenshot or simulator check for mobile layout to the project's gate list, and have the device-check list say it is unverified until one exists.
32. (new) "Build and send new ipa" was repeated on 2026-12-16 although 27 had already named the standing preference: confirm the delivery default (unsigned, Taildrop to iphone192) is saved where the control session loads it, and that it acts with no questions.
33. (new, person answered yes, 2026-12-16) A person's "make a goal to make X good" should become a standing goal, not a one-off batch that ends with an idle run: a timer watcher compares the app with the README goals, files the next work, and keeps running. Builds on 30.
34. (new, person answered yes, 2026-12-16) A check by an agent should exercise what the person will actually do, not only the task text. Here: stream to the iPhone held upright from a Sunshine host. T33 and T40 passed while the phone showed the desktop sideways (fixed in B25). Builds on 31.
35. (new) "taildrop me a new build" came with "i connected and the screen went black on both devices" within two minutes: a delivered build was never connected to a Host before it was sent. A build-delivery step should run a smoke connect (against the offline stream fixture, or flag it unverified in the message that carries the build) so a black screen is not the first test. No task for the black screen shows in the run log; a bug report from a person's message should be filed by the control session at once.
36. (new) A question about product state ("has lumen got better?", "is there a macos build?") has no cheap answer source: the control session must piece it from the run log. A per-project "what you can run today" summary (platforms with a delivered build, last verified stream) kept current by the watcher would answer both in one line.
37. (new) The person asked about a macOS build, suggested a .dmg, and five hours later said "Yes, add ..." to an offer: F58 had already been built from it at 17:27 local, so the Yes came after the work. A control session that offers a build task and sees it start should say "queued, done at HH:MM" in one line instead of leaving an open offer; the person otherwise answers a question already settled. Related: 35 (black screen) was filed as B35 by the watcher, not the control session, and its answer needs the person to change a Host script, which the runner cannot do; say that in one plain line on the card.
38. (new) A person's "Yes" to build on the MacBook Air queued a task that cannot start while the Mac is asleep, and nothing tells the person for two days. When a task needs a shared device that is offline and has waited past about an hour, push one line ("T86 waits for the MacBook Air: open its lid") instead of leaving it in the run log; the offline-retry task in 25 covers only the retry.
