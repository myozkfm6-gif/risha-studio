set -e
D=/opt/imggen-test
echo "SPEC cores=$(nproc) $(free -m | awk '/Mem:/{print "ram_mb="$2" free_mb="$7}') $(free -m | awk '/Swap:/{print "swap_mb="$2}') disk_free=$(df -BG --output=avail /opt | tail -1 | tr -d ' ')"
[ "$(df -BG --output=avail /opt | tail -1 | tr -dc 0-9)" -ge 9 ] || { echo "STOP: not enough disk"; exit 3; }
mkdir -p $D && tar xzf /tmp/imggen.tgz -C $D
python3 -c 'import venv,ensurepip' 2>/dev/null || { apt-get update -qq && apt-get install -y -qq python3-venv >/dev/null; }
[ -x $D/venv/bin/python ] || python3 -m venv $D/venv
$D/venv/bin/pip install -q --no-cache-dir torch --index-url https://download.pytorch.org/whl/cpu
$D/venv/bin/pip install -q --no-cache-dir diffusers transformers accelerate peft safetensors pillow
C=0,1; [ "$(nproc)" -lt 2 ] && C=0
HF_HOME=$D/hf nice -n 10 taskset -c $C $D/venv/bin/python $D/gen.py
tar czf /tmp/imggen-out.tgz -C $D out
