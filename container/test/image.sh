#!/bin/bash
# Checks a finished image: hardened start, web interface, restart, user of Unraid, security holes.
#   container/test/image.sh [image]
set -euo pipefail
IMAGE=${1:-selfremote-server}; T=$(mktemp -d); trap 'docker rm -f sr-check sr-check-unraid >/dev/null 2>&1; rm -rf "$T"' EXIT
KEY=ea4a6c63e29c520abef5507b132ec5f9954776aebebe7b92421eea691446d22c # public half of the throwaway key in keys.mjs
HARD="--read-only --cap-drop ALL --security-opt no-new-privileges --memory 256m --pids-limit 100"
healthy() { for _ in $(seq 45); do [ "$(docker inspect -f '{{.State.Health.Status}}' "$1")" = healthy ] && { echo "$1 healthy"; return; }; sleep 1; done; docker logs "$1"; return 1; }
expect() { local got; got=$(curl -sk -o /dev/null -w '%{http_code}' "${@:2}"); echo "$got ${*: -1}"; [ "$got" = "$1" ]; }

mkdir "$T/data" "$T/own" "$T/foreign"; chown 1000:1000 "$T/data"; chown 99:100 "$T/own"; chown 0:0 "$T/foreign"; chmod 755 "$T" "$T/foreign"
docker run -d --name sr-check $HARD -v "$T/data:/data" -p 127.0.0.1:18080:8080 -p 127.0.0.1:18081:8081 -e SELFREMOTE_KEY=$KEY "$IMAGE" >/dev/null
docker run -d --name sr-check-unraid $HARD --user 99:100 -v "$T/own:/data" "$IMAGE" >/dev/null
healthy sr-check; healthy sr-check-unraid
for path in / /js/app.js /pkg/selfremote_web.js /pkg/selfremote_web_bg.wasm /vendor/xterm.mjs /fonts/Exo2.ttf; do expect 200 "https://127.0.0.1:18081$path"; done
expect 401 https://127.0.0.1:18081/api/state
expect 403 -H 'X-Forwarded-For: 203.0.113.5' https://127.0.0.1:18081/
expect 404 http://127.0.0.1:18080/js/app.js
[ "$(docker exec sr-check stat -c %a /data/web.key)" = 600 ]
docker stop sr-check >/dev/null; [ "$(docker inspect -f '{{.State.ExitCode}}' sr-check)" = 0 ]; docker start sr-check >/dev/null; healthy sr-check
if docker run --rm $HARD -v "$T/foreign:/data" -e SELFREMOTE_KEY=$KEY "$IMAGE" >/dev/null 2>&1; then echo "starts without permission for its folder"; exit 1; fi
docker run --rm -v /var/run/docker.sock:/var/run/docker.sock aquasec/trivy:0.77.0 image --quiet --scanners vuln,secret --severity HIGH,CRITICAL --exit-code 1 "$IMAGE"
echo "image ok"
