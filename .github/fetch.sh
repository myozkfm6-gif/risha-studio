WANT=1
# إذا اكو تشغيلتين من تجربتي، أوقف الأحدث بس (الي شغلتها بالغلط)
while [ "$(pgrep -fc '^/opt/imggen-test/venv/bin/python')" -gt 1 ]; do
  n=$(pgrep -n -f '^/opt/imggen-test/venv/bin/python'); pp=$(ps -o ppid= -p $n | tr -d ' ')
  echo "stop duplicate" >&2; kill $pp $n 2>/dev/null; sleep 3
done
for i in $(seq 1 90); do [ $(ls /opt/imggen-test/out/lion*.png 2>/dev/null | wc -l) -ge $WANT ] && break; sleep 10; done
echo "images=$(ls /opt/imggen-test/out/lion*.png 2>/dev/null | wc -l) procs=$(pgrep -fc '^/opt/imggen-test/venv/bin/python') $(cat /opt/imggen-test/out/sec* 2>/dev/null | tr '\n' ' ')" >&2
tar czf - -C /opt/imggen-test out
