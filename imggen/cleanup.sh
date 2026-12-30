echo "== before"; df -h / | tail -1; free -h | sed -n 2p
for s in shakhbat-bot shakhbat-agents shakhbat-a shakhbat-brain risha-bot risha-agents; do
  systemctl disable --now $s.service >/dev/null 2>&1; echo "$s: $(systemctl is-active $s) / $(systemctl is-enabled $s 2>/dev/null)"
done
if [ -d /opt/shakhbat/models ]; then du -sh /opt/shakhbat/models; rm -rf /opt/shakhbat/models; fi
[ -e /opt/shakhbat/models ] && echo "models STILL there" || echo "models removed"
echo "mcp: $(systemctl is-active risha-mcp risha-mcp-tunnel | tr '\n' ' ')"
echo "== after"; df -h / | tail -1; free -h | sed -n 2p
echo "== left in shakhbat"; du -sh /opt/shakhbat/* 2>/dev/null
echo "== big folders"; du -xsh /* /var/* 2>/dev/null | grep -E '^[0-9.]+G'
