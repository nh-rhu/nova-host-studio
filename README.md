Nova Host Studio

A website builder with a Rust backend and a drag-and-drop visual editor. Build pages, publish them, connect your own domain, and generate layouts with AI.

Features

- Accounts with secure password hashing and token login
- Projects with multiple websites each
- Visual editor and ready-made templates
- One-click publishing to a public page
- Custom domains, verified through a DNS record
- Image uploads
- AI page generation (needs an API key)

Install on Proxmox

Open the Proxmox host shell and run:

bash -c "$(curl -fsSL https://raw.githubusercontent.com/nh-rhu/nova-host-studio/main/install.sh)"

The script creates a Debian container, installs Rust, builds the app, and starts it as a service. When it finishes, it prints the address to open, on port 8080.

During install it asks which AI provider you want and for your API key. You can skip this and add it later. Only Anthropic works at the moment.

The installer runs as root on your Proxmox host, so read install.sh before you run it.

Settings

Settings live in the .env file inside the container, at /opt/novastudio/.env.

| Setting | Purpose |
| JWT_SECRET | Login secret, 32 or more characters. The installer generates one. |
| BIND_ADDR | Address and port to listen on |
| FRONTEND_DIR | Folder holding the editor files |
| AI_API_KEY | Key for AI generation |
| AI_API_URL | AI provider address |
| AI_MODEL | AI model name |

Keep your .env private. Never commit it to GitHub.

Folder layout

- backend/ holds the Rust server, database migrations and tests
- frontend/ holds the editor: index.html, app.js, style.css
- install.sh is the Proxmox installer

Install on your laptop (Windows)

1. Install Rust from https://rustup.rs. When it asks, also install the Visual Studio Build Tools with the C++ workload.
2. Install Git from https://git-scm.com.
3. Open PowerShell and run:

git clone https://github.com/nh-rhu/nova-host-studio
cd nova-host-studio\backend

4. Create a file called .env in the backend folder with these lines. Replace the secret with 32 or more random characters:

JWT_SECRET=replace-this-with-32-or-more-random-characters
FRONTEND_DIR=../frontend

5. Start the server:

cargo run --release

The first build takes a few minutes. When it says it is listening, open http://127.0.0.1:8080 in your browser.

To use AI generation, add AI_API_KEY=your-key to the same .env file and restart.

Install on your laptop (Mac or Linux)

1. Install Rust by running this in a terminal:

curl https://sh.rustup.rs -sSf | sh

2. On a Mac, install the command line tools with xcode-select --install. On Ubuntu or Debian, run sudo apt install -y build-essential pkg-config curl git.
3. Download and enter the project:

git clone https://github.com/nh-rhu/nova-host-studio
cd nova-host-studio/backend

4. Create the .env file with a secret of 32 or more random characters:

printf 'JWT_SECRET=%s\nFRONTEND_DIR=../frontend\n' "$(head -c 48 /dev/urandom | base64 | tr -d '=+/')" > .env

5. Start the server:

cargo run --release

When it says it is listening, open http://127.0.0.1:8080 in your browser. To use AI generation, add AI_API_KEY=your-key to .env and restart.

Tests

Run cargo test in the backend folder.
