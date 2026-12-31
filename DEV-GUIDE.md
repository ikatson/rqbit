# Development guide

## Rust

Nothing special here. I run with

    make devserver

## Web UI

Start the server

    make devserver

Run Web UI dev

    make webui-dev

### UI localization

Web UI and Desktop share [en.json](crates/librqbit/webui/src/locales/en.json).
Add a sibling JSON file named after a BCP 47 language tag (e.g. `pt-BR.json`).
Vite bundles the files at build time; no registration or runtime fetch is needed.
At startup the UI tries each browser/WebView language and its parent tags in
order. Missing or empty strings fall back to English.

Keep the nested keys, `{{placeholders}}` and paired component tags (e.g.
`<code>`, `<playlist>`). Use the locale's i18next plural suffixes for counts
(`_one`, `_few`, `_many`, `_other`, etc.). Add new messages to English first;
use `t("files.selected", { count, size })` for text and `Trans` for inline JSX.

From the repository root (Node.js 22.12+):

    npm ci
    npm run test:i18n --workspace=rqbit-webui
    npm run build --workspaces

## Desktop app

Stop the devserver, otherwise ports will conflict.

Install deps

    cargo install tauri-cli
    make webui-deps

Run tauri dev

    cargo tauri dev
