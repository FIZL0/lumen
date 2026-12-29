#!/bin/sh
# T181, runs in the Test host's container: a big clock on its desktop, and a new desktop colour every second, so
# that a screenshot of lumen shows when its picture was made.
export DISPLAY=:99
xterm -fa Monospace -fs 60 -geometry 14x2+300+300 -e sh -c 'while :; do printf "\r%s" "$(date +%T.%1N)"; sleep 0.1; done' &
while :; do
  for colour in '#804000' '#008040' '#400080' '#808000' '#004080'; do
    xsetroot -solid "$colour"
    sleep 1
  done
done
