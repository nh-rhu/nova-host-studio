#!/usr/bin/env bash
set -euo pipefail

CTID=$(pvesh get /cluster/nextid)
HOSTNAME="novastudio"
STORAGE="local-lvm"
TEMPLATE_STORAGE="local"
REPO="https://github.com/nh-rhu/nova-host-studio"

echo "Updating template list..."
pveam update
TEMPLATE=$(pveam available --section system | awk '/debian-12-standard/ {print $2}' | tail -1)
pveam download "$TEMPLATE_STORAGE" "$TEMPLATE"

echo "Creating container $CTID..."
pct create "$CTID" "$TEMPLATE_STORAGE:vztmpl/$TEMPLATE" \
  --hostname "$HOSTNAME" \
  --cores 2 --memory 2048 --rootfs "$STORAGE:8" \
  --net0 name=eth0,bridge=vmbr0,ip=dhcp \
  --unprivileged 1 --features nesting=1 --onboot 1
pct start "$CTID"
sleep 8

echo "Installing build tools..."
pct exec "$CTID" -- bash -c "apt-get update && apt-get install -y build-essential pkg-config curl git"
pct exec "$CTID" -- bash -c "curl https://sh.rustup.rs -sSf | sh -s -- -y"

echo "Downloading and building Nova Host Studio..."
pct exec "$CTID" -- bash -c "git clone $REPO /opt/novastudio-src"
pct exec "$CTID" -- bash -c "cd /opt/novastudio-src/backend && /root/.cargo/bin/cargo build --release"

echo "Setting up the app..."
pct exec "$CTID" -- bash -c "mkdir -p /opt/novastudio && cp /opt/novastudio-src/backend/target/release/nova-host-studio /opt/novastudio/ && cp -r /opt/novastudio-src/frontend /opt/novastudio/frontend"
pct exec "$CTID" -- bash -c "printf 'JWT_SECRET=%s\nBIND_ADDR=0.0.0.0:8080\nFRONTEND_DIR=/opt/novastudio/frontend\n' \"\$(head -c 48 /dev/urandom | base64 | tr -d '=+/')\" > /opt/novastudio/.env"

echo ""
echo "Choose your AI provider:"
echo "  1) Anthropic (Claude)"
echo "  2) Google Gemini"
echo "  3) OpenAI"
echo "  4) Skip, set it up later"
read -rp "Number: " CHOICE

case "$CHOICE" in
  1) AI_URL="https://api.anthropic.com/v1/messages"; AI_MODEL="claude-sonnet-5-5" ;;
  2) AI_URL="https://generativelanguage.googleapis.com/v1beta/openai/chat/completions"; AI_MODEL="gemini-2.5-flash" ;;
  3) AI_URL="https://api.openai.com/v1/chat/completions"; AI_MODEL="gpt-4o" ;;
  *) AI_URL="" ;;
esac

if [ -n "$AI_URL" ]; then
  read -rsp "Paste your API key (hidden): " AI_KEY
  echo ""
  pct exec "$CTID" -- bash -c "printf 'AI_API_URL=%s\nAI_MODEL=%s\nAI_API_KEY=%s\n' '$AI_URL' '$AI_MODEL' '$AI_KEY' >> /opt/novastudio/.env"
fi

pct exec "$CTID" -- bash -c "cat > /etc/systemd/system/novastudio.service <<'EOF'
[Unit]
Description=Nova Host Studio
After=network.target
[Service]
WorkingDirectory=/opt/novastudio
ExecStart=/opt/novastudio/nova-host-studio
Restart=on-failure
[Install]
WantedBy=multi-user.target
EOF"
pct exec "$CTID" -- systemctl enable --now novastudio

IP=$(pct exec "$CTID" -- hostname -I | awk '{print $1}')
echo "Done. Open http://$IP:8080"
