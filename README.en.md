<div align="center">

<img src="assets/logo-bywan.svg" alt="Bywan logo" width="180">

# Bywan

**The source of [bywan.my.id](https://bywan.my.id)** — the Bywan portfolio,
app intro pages, and the small rooms that live under the same domain.

[![bywan.my.id](https://img.shields.io/badge/bywan.my.id-live-e50914?style=flat-square)](https://bywan.my.id)
![GitHub Pages](https://img.shields.io/badge/deploy-GitHub%20Pages-1a1a1a?style=flat-square)

[Hosted here](#hosted-here) · [Repository contents](#repository-contents) ·
[Deploy](#deploy) · [Bahasa Indonesia](README.md)

</div>

---

This repository is the source of **bywan.my.id**: one repository, one
domain, several rooms. The root holds the Bywan portfolio; the folders hold
the other pages and applications deployed from the same place.

The portfolio is currently being redesigned together with Muse, with the
preview in a fork before it goes live. The version currently shown at
bywan.my.id is not final.

## Hosted here

| Address | Contents |
|---|---|
| [bywan.my.id](https://bywan.my.id) | The Bywan portfolio as a brand & motion designer; currently being redesigned together with Muse, previewed in a fork first |
| [bywan.my.id/oasis](https://bywan.my.id/oasis/) | The intro page for **Oasis**, the lightweight music player from Bywan |
| [bywan.my.id/minggukalaitu](https://bywan.my.id/minggukalaitu) | **Minggu Kala Itu** — a childhood Sunday-morning room with a CRT television that plays YouTube videos |

## Repository contents

| Folder / file | Contents |
|---|---|
| [`index.html`](index.html) | The bywan.my.id home page |
| [`oasis/`](oasis/) | The Oasis intro page, download files (`Oasis.exe`, `Oasis.apk`), and its update manifests |
| [`minggukalaitu/`](minggukalaitu/) | Minggu Kala Itu |
| [`assets/`](assets/) | Logo, icons, and shared assets for the home page |
| [`bywan-agent/`](bywan-agent/) | Bywan Agent |
| [`bywan-agent-qt/`](bywan-agent-qt/) | Bywan Agent (Qt) — see the README inside it |
| [`talk-mcp/`](talk-mcp/) | Talk MCP |
| [`CNAME`](CNAME) | GitHub Pages custom domain: `bywan.my.id` |
| [`og-image.png`](og-image.png) | The preview image shown when the link is shared |

## Deploy

Deployment runs through GitHub Pages from the `main` branch, with the custom
domain set through [`CNAME`](CNAME). A push to `main` goes live at
bywan.my.id. A new folder in this repository automatically becomes a new
address under the same domain.

<div align="center">

Other repositories: [Oasis](https://github.com/bywanOS/Oasis) ·
[Nomad](https://github.com/bywanOS/Nomad) ·
[Wanna](https://github.com/bywanOS/Wanna) ·
[receipts-please](https://github.com/bywanOS/receipts-please)

</div>
