WANT=4
for i in $(seq 1 90); do [ $(ls /opt/imggen-test/out/v2_*.png 2>/dev/null | wc -l) -ge $WANT ] && break; sleep 10; done
echo "images=$(ls /opt/imggen-test/out/v2_*.png 2>/dev/null | wc -l) procs=$(pgrep -fc '^/opt/imggen-test/venv/bin/python') $(cat /opt/imggen-test/out/v2sec* 2>/dev/null | tr '\n' ' ')" >&2
tar czf - -C /opt/imggen-test out
