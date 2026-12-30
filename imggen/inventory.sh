echo "== disk"; df -h / | tail -1; free -h | sed -n 2,3p
echo "== services"; systemctl list-units --type=service --state=running,failed --no-legend --plain | awk '{print $1,$3}' | grep -vE '^(systemd|dbus|cron|ssh|getty|serial|rsyslog|polkit|networkd|unattended|user@|multipathd|snapd|udisks|ModemManager|fwupd|upower|packagekit|qemu|chrony|irqbalance|atd)'
echo "== opt"; du -sh /opt/* /srv/* /var/lib/ollama /usr/share/ollama /root/.cache /root/.ollama /home/*/.cache /home/*/.ollama /var/lib/docker 2>/dev/null
echo "== ollama"; command -v ollama && ollama list 2>/dev/null
echo "== model files"; find / -xdev -type f -size +100M \( -iname '*.gguf' -o -iname '*.safetensors' -o -iname '*.bin' -o -iname '*.onnx' -o -iname '*.pt' -o -iname '*.pth' -o -iname 'sha256-*' \) -printf '%s %p\n' 2>/dev/null | grep -v '^.* /proc' | awk '{printf "%.1fGB %s\n",$1/1e9,$2}'
echo "== docker"; command -v docker >/dev/null && docker ps -a --format '{{.Names}} {{.Image}} {{.Status}}' 2>/dev/null
echo "== crontab"; crontab -l 2>/dev/null | grep -vE '^\s*#' | awk '{print $1,$2,$3,$4,$5,$6}'
