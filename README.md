<!--
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/02 14:18:54.923033
+ Revised: 	2026/12/29 12:42:53.012438
-->

<div align="center">

<img src="docs/img/clavren-logo.svg" width="144" alt="Clavren's mark: a white key on a blue square">

# Clavren

### Licence keys for Breren apps, checked by your own server

Clavren makes the keys you hand out, makes sure each one works on a single computer, and lets you
move or cancel a key whenever you need to. It runs on a Raspberry Pi you own.

<a href="docs/deployment.md"><img src="https://img.shields.io/badge/Install_on_a_Raspberry_Pi-2f54d6?style=for-the-badge&logo=raspberrypi&logoColor=white" alt="Install on a Raspberry Pi"></a>

<a href="https://github.com/Ran-n/clavren/releases/latest"><img src="https://img.shields.io/badge/GitHub-releases-555?style=flat-square&logo=github" alt="GitHub releases"></a>
<a href="https://gitlab.com/Ran-n/clavren/-/releases"><img src="https://img.shields.io/badge/GitLab-releases-555?style=flat-square&logo=gitlab" alt="GitLab releases"></a>

<a href="https://github.com/Ran-n/clavren/releases/latest"><img src="https://img.shields.io/github/v/release/Ran-n/clavren?label=version" alt="Latest version"></a>
<a href="docs/deployment.md#before-you-start"><img src="https://img.shields.io/badge/server-Raspberry_Pi-555" alt="Server: Raspberry Pi"></a>
<a href="docs/client-integration.md"><img src="https://img.shields.io/badge/apps-Windows-555" alt="Apps: Windows"></a>
<a href="LICENSE"><img src="https://img.shields.io/badge/license-PBL_v2.1-555" alt="License: PayBack License v2.1"></a>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/img/licences-dark.png">
  <img src="docs/img/licences-light.png" width="900" alt="The Licences page: seven keys for Avalio Lite, each masked with Reveal and Copy buttons, its customer, its state (unused, in use, revoked or test), when it was issued and activated, and when it expires">
</picture>

<a href="#why-clavren">Why</a> ·
<a href="#a-closer-look">A closer look</a> ·
<a href="#how-a-key-works">How a key works</a> ·
<a href="#install-on-a-raspberry-pi">Install</a> ·
<a href="#getting-started">Getting started</a> ·
<a href="#privacy-and-your-data">Privacy</a> ·
<a href="#questions">Questions</a> ·
<a href="#run-from-source">Run from source</a> ·
<a href="#technical-details">Technical details</a>

</div>

> [!NOTE]
> Clavren 0.11.0: the server, the dashboard, the client library and the Raspberry Pi deployment
> are built and tested, and the dashboard updates the server itself. Apps add it with the client
> library ([client integration](docs/client-integration.md)); avalio-lite is the first planned.
> What's next is in [TODO.md](TODO.md), ideas not planned yet in [BACKLOG.md](BACKLOG.md), and
> every change in the [changelog](CHANGELOG.md).

---

## Why Clavren?

Selling an app means handing out keys, and then answering for them: a key passed to a friend, a
customer with a new laptop, a school whose network blocks the internet. Clavren keeps that in your
hands, on your own server, without a licensing company in the middle.

- **One key, one computer.** A key works on the first computer it's entered on, and nowhere else.
- **Works offline.** Apps keep working without internet for as many days as you set per product (30 unless you change it, from 2 to 3,650), so a blocked school network or a server outage doesn't lock anyone out.
- **Customers can move.** After a reinstall or a new PC, you free their key in one click and they enter the same key again.
- **You stay in control.** Cancel any key, used or not, and it stops on any computer that goes online within about a day. See who has each key and every computer it has been on.
- **Permanent or until a date.** Sell for good, or for a school year and extend it later.
- **Prices on record.** Every key issued records what it was charged, or that it was free, and the Overview adds it up.
- **Let people try it.** Give an app a trial measured in the time it's actually open, say 2 hours, with no key and no sign-up. It needs the internet only to start, and deleting the app's data doesn't start it again.
- **People can apply.** Open a product to applications and people ask for a licence from inside your app or on a web form. An approved key activates in the app by itself.
- **A front page for your apps.** Your address lists every app people can get a key for, with its logo and price, in English, Galician or Spanish.
- **Test licences.** Every new product comes with a test key that works on as many of your own computers as you like, kept out of the numbers.

---

## A closer look

Everything happens in one dashboard, served by the Pi at your own address, under `/admin`:

| Page | What it's for |
|------|---------------|
| **Overview** | How many keys are unused, in use and revoked, what was charged, backups and updates |
| **Licences** | Issue keys, find them, copy, reset, revoke, edit notes and prices, in bulk too |
| **Customers**, **Products** | Who has keys, and what each app sells (price, offline days, trial, applications) |
| **Activations** | Every computer a key has been on |
| **Applications** | Requests for a licence, to approve or reject |
| **Purchases** | Keys sold online: who paid, what went back |
| **Audit log**, **Account** | Who did what and when; your password, authenticator, sessions, paired devices and API tokens |

<table>
  <tr>
    <td width="50%">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="docs/img/overview-dark.png">
        <img src="docs/img/overview-light.png" alt="The Overview: a warning that there is no backup yet, one licence application waiting, licence counts, the amount charged, computers and products, and the server version">
      </picture>
      <br><b>Overview</b><br>What needs you today, and how it is going.
    </td>
    <td width="50%">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="docs/img/licence-in-use-dark.png">
        <img src="docs/img/licence-in-use-light.png" alt="A licence in use: its masked key, product, customer, expiry and price, the Copy message, Reset, Revoke and Delete buttons, and the computer it runs on">
      </picture>
      <br><b>One licence</b><br>Its customer, its price and the computer it is on.
    </td>
  </tr>
  <tr>
    <td width="50%">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="docs/img/applications-dark.png">
        <img src="docs/img/applications-light.png" alt="The Applications page: one waiting application from a teacher who wants to try the app with two groups, with Approve, Reject and Delete">
      </picture>
      <br><b>Applications</b><br>Approve or reject a request in one click.
    </td>
    <td width="50%">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="docs/img/apply-dark.png">
        <img src="docs/img/apply-light.png" alt="The public form for applying for an Avalio Lite licence: name, email and an optional message">
      </picture>
      <br><b>The application form</b><br>What people see when they ask for a key.
    </td>
  </tr>
</table>

Keys are hidden until you reveal them, and everything you change is saved where you change it,
with no dialogs. The dashboard follows your system's light or dark theme, works on a phone, and
signs every admin in with a password and an authenticator code. Clavren's admin app pairs once with a
code from the **Account** page, and then signs in with a key of its own, behind your fingerprint or PIN.

You can also ask Claude about your sales and licences: by default it only reads your server
and sees nobody's name. If you allow it, it also makes licences, products and other changes, and asks you
before each one ([Connecting Claude](docs/mcp.md)).

---

## How a key works

1. You issue a key to a customer on the **Licences** page, for example `BRN-7KPX-4M9D-QW2R-8NFC`; it is copied as soon as it's issued, and **Copy message** gives you a ready-to-send email with it.
2. The customer types the key into the app. Clavren checks it belongs to that app and isn't in use elsewhere, then ties it to that computer.
3. The app starts straight away with its saved licence, and quietly confirms with Clavren once a day whenever it's online. Without internet it keeps working for its product's offline days.
4. If the customer gets a new computer, you **Reset** the key; the old computer locks and the same key works on the new one.
5. If you **Revoke** a key, it never works again. A computer using it locks within about a day if it's online, or once its product's offline days run out if it never goes online.

---

## Install on a Raspberry Pi

Get the latest release from [GitHub](https://github.com/Ran-n/clavren/releases/latest) or
[GitLab](https://gitlab.com/Ran-n/clavren/-/releases): the same files are on both.

| System | File | What it is |
|--------|------|------------|
| Raspberry Pi 3 B+ or newer, 64-bit Raspberry Pi OS Bookworm or newer (or any arm64 Debian 12+) | `clavren-X.Y.Z-aarch64-linux.tar.gz` | **The bundle. Pick this one.** Both programs and the installer: unpack it and run `deploy/install.sh`, or run Clavren from the folder as it is |

```sh
sudo ./deploy/install.sh --public-url https://licences.example.com
```

The script sets up PostgreSQL, the service, nightly backups, update checks and your admin
account. Then point HTTPS at it (a Cloudflare Tunnel or a reverse proxy).
[deployment.md](docs/deployment.md) walks through every step, with or without the script.

When a newer release is out, the **Overview** says so, and its **Update** button installs it after
a backup. Your data, settings and keys stay as they are.

<details>
<summary><b>Check that a download is genuine</b></summary>

Each release file has a BLAKE3 checksum (`.b3`) and a minisign signature (`.minisig`, from 0.8.0
on) next to it:

```sh
b3sum -c clavren-X.Y.Z-aarch64-linux.tar.gz.b3
minisign -Vm clavren-X.Y.Z-aarch64-linux.tar.gz -P RWSeVHL0kmMcts798vEs53odT4r0t8PStLiezJ3lbhlFmm273RvGtmi3
```

The release keys, signing key first, then the backup kept offline for replacing a lost key:

```text
RWSeVHL0kmMcts798vEs53odT4r0t8PStLiezJ3lbhlFmm273RvGtmi3
RWQZWnsyFgMHJY/onaEvFdvCwjlp1KohVYTZfyO+azx0V714QH/fJLj4
```

The dashboard's updater checks the same signature before it downloads anything, and installs
nothing that doesn't verify.
</details>

---

## Getting started

1. Install Clavren on the Pi and give it an HTTPS address ([above](#install-on-a-raspberry-pi)).
2. Open that address with `/admin` at the end, sign in with the admin account the script made, and scan the authenticator code with your phone.
3. On **Products**, add your app: its name, logo, price per key and how many days it may stay offline.
4. On **Licences**, press **Issue licences**, pick the product and a customer, and send the key with **Copy message**.
5. Build the app with the client library ([client integration](docs/client-integration.md)), and the key activates on the customer's computer.

---

## Privacy and your data

- **Your server, your data.** Customers, keys, computers and applications live in the PostgreSQL database on your Pi, and in its backups on your own drive. Nothing goes to Breren or anyone else.
- **What an app sends.** When a key is entered: the key, the computer's public key and name, the platform and the app's version. Once a day after that: a signed check with the app's version. All of it to your server only.
- **What a trial sends.** An app with a trial contacts your server when it's first opened without a key, every 15 minutes of use, and once a day after the trial ended or when there is none. It sends the time used, a random code for the installation and a code for the computer, made from Windows' own ID, that can't be turned back into it and is different for each app. No name, email or computer name. The code is kept until you delete the product.
- **Cloudflare.** If you serve HTTPS through a Cloudflare Tunnel, the traffic passes through Cloudflare, which could technically read it, keys included.
- **Claude, if you connect it.** What it reads through `clavren-mcp` goes to Anthropic with your conversation. It gets no names, emails, notes or messages unless you make its token for them, and a licence key only if you ask it to show one. It changes nothing unless you make its token for that too, which also lets it see people's names and notes, and then Claude Code asks you each time.
- **Keys are kept encrypted.** Licence keys and authenticator secrets are encrypted in the database with a master key on the Pi; admin passwords are stored only as hashes.
- **Update checks.** Every six hours the server asks GitHub and GitLab for the newest release, sending nothing but its version. `CLAVREN_UPDATE_SOURCE=off` turns this off.
- **Buying a key.** If you sell online, the buyer pays on Stripe's page: Stripe gets their name, email and card, and tells your server the name and email. Card numbers never reach your server.
- **The application form.** It sends the applicant's name, email and message to your server. If you turn on Cloudflare Turnstile, Cloudflare sees the visitor while it checks they are a person.

> [!WARNING]
> Keep a backup of the master key with your database backups (the nightly backup does). Without
> it, the keys in the database can't be read again, and every key would have to be issued anew.

---

## Questions

<details>
<summary><b>Is it free?</b></summary>

Personal and non-commercial use is free. Commercial use needs a revenue-share agreement under the [PayBack License (PBL) v2.1](LICENSE).
</details>

<details>
<summary><b>Do I need an account with anyone?</b></summary>

No. Clavren runs on your own Pi; nobody else signs you in or keeps your keys. You need a domain name for its address, and a free Cloudflare account if you serve HTTPS through a Cloudflare Tunnel.
</details>

<details>
<summary><b>Which apps does it work with?</b></summary>

Any app built with the `clavren-client` Rust library: Breren's apps first. An app in another language can talk to the same HTTP API ([client integration](docs/client-integration.md)).
</details>

<details>
<summary><b>Which computers does it run on?</b></summary>

The server runs on a Raspberry Pi 3 B+ or newer with a 64-bit system, or on another arm64 Debian machine; on an x86-64 machine you build it from source. The client library keeps its licence safely on Windows today.
</details>

<details>
<summary><b>Does it replace a licensing service?</b></summary>

Yes, for apps you sell yourself: it does what a hosted licence-key service does (issue, activate, check, revoke), without the monthly fee or a third party holding your customers' details. It can sell keys too, through your own Stripe account.
</details>

<details>
<summary><b>How do I update it?</b></summary>

Press **Update** on the Overview when it says a newer release is out. It backs up first, checks the release's signature and installs it. Running the install script of a newer release upgrades too.
</details>

<details>
<summary><b>The dashboard signs me in, then shows the sign-in page again</b></summary>

Open it at your `https://` address, not the Pi's IP: the sign-in cookie is only sent over HTTPS. More in [Troubleshooting](docs/deployment.md#troubleshooting).
</details>

<details>
<summary><b>What happens if the Raspberry Pi is off?</b></summary>

Apps keep working on their saved licence for their product's offline days (30 by default). Only a new activation needs the server to be up.
</details>

<details>
<summary><b>Can someone share their key with a friend?</b></summary>

No. Once a key is in use on one computer, entering it on another one is refused.
</details>

<details>
<summary><b>How do I report a problem?</b></summary>

Open an issue on [GitHub](https://github.com/Ran-n/clavren/issues) or [GitLab](https://gitlab.com/Ran-n/clavren/-/issues), as described in [Reporting Bugs](CONTRIBUTING.md#reporting-bugs). Never include a licence key or a password in it.
</details>

---

## Run from source

You need [Rust](https://rustup.rs/), [Node.js](https://nodejs.org/) 22 or newer and
[PostgreSQL](https://www.postgresql.org/) 17.

```sh
git clone https://github.com/Ran-n/clavren.git
cd clavren
cargo dev    # the server and dashboard, on http://localhost:8080/admin
```

`cargo dev` starts a local, disposable database (never your own), builds the dashboard, sets up
the first admin, then runs the server until Ctrl+C. It is for trying and working on Clavren, not
for running it for customers: for that, [install it on a Pi](#install-on-a-raspberry-pi).

**Test it:** `cargo test` (with the local database from `.\scripts\local-db.ps1`), and
`npm run e2e` in `web/admin` for the dashboard. `scripts\coverage.ps1` runs every test under
coverage and fails under 97% of lines.

**Build it:** `cargo xtask release` cross-builds and packs the Raspberry Pi bundle.

The full guide, with the GitLab address, is [development.md](docs/development.md).

---

## Contributing

Contributions are welcome: [CONTRIBUTING.md](CONTRIBUTING.md) explains how to report bugs, suggest
features and send changes. Contributors are recorded in [CONTRIBUTORS](CONTRIBUTORS), which is also
the license's revenue-share record.

---

## Technical details

| Document | What's in it |
|----------|--------------|
| [docs/spec.md](docs/spec.md) | The full specification: data model, protocol, security, deployment, tests |
| [docs/design-decisions.md](docs/design-decisions.md) | Why it's built this way and where it departs from the usual defaults |
| [docs/api.md](docs/api.md) | The HTTP API, with test vectors, and the `clavren-admin` commands |
| [docs/client-integration.md](docs/client-integration.md) | Adding licensing to a desktop app with `clavren-client`, or without it in another language |
| [docs/deployment.md](docs/deployment.md) | Installing and upgrading on a Raspberry Pi, step by step |
| [docs/mcp.md](docs/mcp.md) | Letting Claude use your server: setting it up, what it can ask, making changes, personal data |
| [docs/backup-and-recovery.md](docs/backup-and-recovery.md) | Nightly backups and restoring onto a fresh Pi |
| [docs/development.md](docs/development.md) | Build, checks, tests, project layout, conventions, releases |
| [CONTRIBUTING.md](CONTRIBUTING.md) | How to report bugs, suggest features and submit changes |
| [CHANGELOG.md](CHANGELOG.md) | What changed in each version |
| [TODO.md](TODO.md), [BACKLOG.md](BACKLOG.md) | The planned work, and ideas not planned yet |
| [CONTRIBUTORS](CONTRIBUTORS) | Who contributed, and the license's revenue-share record |

**Built with** Rust (Axum, SQLx, Tokio), PostgreSQL, React and TypeScript.

**Credits:** no third-party icons or artwork; the Clavren and Breren marks are Breren's own.

---

## License

[PayBack License (PBL) v2.1](LICENSE): free for personal and non-commercial use; commercial use requires a revenue-share agreement.

---

<div align="center">

<a href="https://breren.com"><img src="docs/img/breren-logo.svg" width="56" alt="Breren"></a>

Made by **[Breren](https://breren.com)**

</div>
