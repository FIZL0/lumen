#!/bin/sh
# R71, runs in the Test host's container: a screen full of new random text each frame, so that the encoder has
# enough to fill the asked bitrate. A still desktop sends next to nothing at any bitrate.
export DISPLAY=:99
exec xterm -fa Monospace -fs 10 -geometry 240x68+0+0 -e sh -c \
  'while :; do head -c 12000 /dev/urandom | base64 -w 0; sleep 0.016; done'
