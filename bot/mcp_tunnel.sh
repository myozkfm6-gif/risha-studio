#!/bin/bash
# نفق آمن صادر (Cloudflare quick tunnel) لخادم MCP: السيرفر خلف NAT فما نحتاج نفتح منافذ.
# كل ما يطلع رابط جديد نكتبه بـ mcp_public ونرسله لصاحب البوت (عبر outbox) ويا الرمز السري.
D=/opt/risha-bot
/usr/local/bin/cloudflared tunnel --no-autoupdate --url http://127.0.0.1:8099 2>&1 | while IFS= read -r line; do
  u=$(printf '%s' "$line" | grep -oE 'https://[a-z0-9-]+\.trycloudflare\.com' | head -1)
  if [ -n "$u" ]; then
    printf '%s' "$u" > $D/mcp_public
    T=$(cat $D/mcp_token)
    printf 'رابط موصل ريشة لـClaude (سري، لا تنشره):\n\n%s/%s/mcp\n\nبتطبيق Claude: الإعدادات ← الموصلات ← إضافة موصل مخصص ← الصق الرابط بخانة Server URL.\n(إذا انعاد تشغيل السيرفر يوصلك رابط جديد تلقائياً)' "$u" "$T" > $D/outbox/risha-mcp-link.txt
    echo "tunnel ready"
  fi
done
