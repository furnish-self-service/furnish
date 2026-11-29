#!/bin/sh
# Test.Furnish/Rendezvous: announces itself ($me), then waits a while for its partner ($partner).
# Exists only if the partner showed up, i.e. both resources were queried at the same time.
set -eu
touch "$me"
e=false
for _ in $(seq 50); do
    if [ -e "$partner" ]; then e=true; break; fi
    sleep 0.1
done
printf '{"me":"%s","partner":"%s","_exist":%s}\n' "$me" "$partner" "$e"
