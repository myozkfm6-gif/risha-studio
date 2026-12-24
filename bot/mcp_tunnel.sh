#!/bin/bash
# نفق آمن صادر لخادم MCP (السيرفر خلف NAT فما نحتاج نفتح منافذ).
# نستعمل localhost.run: نفق Cloudflare المجاني يصد اسم المتصل Claude-User بـ403 (شوف tunnel-test.yml).
# كل ما يطلع رابط جديد نتأكد يمرر Claude، وبعدها نكتبه بـ mcp_public ونرسله لصاحب البوت ويا الرمز السري.
D=/opt/risha-bot
K=$D/tunnel_key
[ -f $K ] || ssh-keygen -q -t ed25519 -N '' -C risha -f $K
ssh -T -i $K -o IdentitiesOnly=yes -o StrictHostKeyChecking=accept-new -o UserKnownHostsFile=$D/tunnel_known_hosts \
    -o ServerAliveInterval=30 -o ServerAliveCountMax=3 -o ExitOnForwardFailure=yes -o ConnectTimeout=20 \
    -R 80:127.0.0.1:8099 nokey@localhost.run </dev/null 2>&1 | while IFS= read -r line; do
  u=$(printf '%s' "$line" | grep -oE 'https://[a-z0-9-]+\.(lhr\.life|lhr\.rocks|localhost\.run)' | grep -v '//admin\.' | head -1)
  [ -n "$u" ] || continue
  [ "$u" = "$(cat $D/mcp_public 2>/dev/null)" ] && { echo "tunnel ready (same url)"; continue; }
  T=$(cat $D/mcp_token); ok=
  printf '%s' "$u" > $D/mcp_public
  for i in 1 2 3 4 5 6; do
    c=$(curl -s -A Claude-User -o /dev/null -w '%{http_code}' -m 15 -X POST "$u/$T/mcp" -H 'Content-Type: application/json' -d '{"jsonrpc":"2.0","id":1,"method":"ping"}')
    [ "$c" = 401 ] && { ok=1; break; }
    sleep 3
  done
  [ -n "$ok" ] || { echo "tunnel up but Claude check failed ($c)"; continue; }
  printf 'رابط موصل ريشة لـClaude (سري، لا تنشره):\n\n%s/%s/mcp\n\nبتطبيق Claude: الموصلات ← احذف موصل ريشة القديم ← زر + ← موصل مخصص ← الصق الرابط ← Connect.\n(إذا تغيّر الرابط يوصلك الجديد هنا تلقائياً، والقديم يوقف)' "$u" "$T" > $D/outbox/risha-mcp-link.txt
  echo "tunnel ready"
done
