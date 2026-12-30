set -e
D=/opt/imggen-test/horse; mkdir -p $D; cd $D; umask 077
[ -s key.pem ] || openssl req -x509 -newkey rsa:2048 -nodes -days 30 -subj /CN=server -keyout key.pem -out cert.pem 2>/dev/null
cat cert.pem
