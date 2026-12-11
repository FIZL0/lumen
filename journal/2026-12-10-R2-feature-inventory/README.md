# R2 Desktop feature inventory

Did: ran scripts/fetch-refs.sh, surveyed ref/artemis, ref/voidlink and ref/moonlight-qt (two read-only
subagents), wrote docs/features.md: 21 features each with ref paths, how it works and a verdict, plus a
ranked build list and a note on why Artemis shows no Tailscale hosts (multicast mDNS only).

Failed or corrected: the brief assumed VoidLink has user-defined custom swipes; the code has only two fixed-purpose
edge swipes (settings, Toolbox) with configurable edge and distance. Neither client sends an orientation field;
portrait is a swapped `mode=WxHxFPS`.

## Not verified
- Nothing was run against a host: all behaviour is read from code, line numbers come from subagent reads and
  were not each re-opened. Why: research task, no live host in the gate.
- Whether Apollo honours `scaleFactor` and a rotated `mode` on resume: needs the T2 test host.
