<!--
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 00:10:09.900554
+ Revised: 	2026/12/29 00:48:09.694748
-->

# Clavren — Connecting Claude

[README](../README.md) · [Spec](spec.md) · [API](api.md) · [Client integration](client-integration.md) · [Deployment](deployment.md) · **Connecting Claude** · [Backup and recovery](backup-and-recovery.md) · [Development](development.md) · [Design decisions](design-decisions.md)

`clavren-mcp` lets Claude read your Clavren server, so you can ask it things like "how many licences
did I sell this month?" or "which applications are waiting?". It is an
[MCP](https://modelcontextprotocol.io/) server: a small program Claude starts on your computer, which
asks your Clavren server on its behalf.

It **only reads**. It has no tool that changes anything, and its API token couldn't: the server
refuses it everywhere but on a few lists. It never sees a licence key.

---

## Set it up

You need a Clavren server of version 0.11.0 or newer, [Rust](https://rustup.rs/) to build the
program, and Windows, which protects the saved token ([other systems](#other-systems)).

1. **Install the program** (`X.Y.Z` is your server's version):

   ```sh
   cargo install --locked --git https://github.com/Ran-n/clavren --tag vX.Y.Z clavren-mcp
   ```

2. **Make a token.** In the dashboard, on the **Account** page, under **API tokens**, press **Make a
   token**. Name it after the program, such as "Claude". Leave **May see personal data** unticked unless
   you want Claude to look people up ([below](#personal-data)). Copy the token: it is shown once.
3. **Connect.** In a terminal of your own, with your server's address:

   ```sh
   clavren-mcp login https://licences.example.com
   ```

   It asks for the token without showing it, checks it with the server, and saves it protected for your
   Windows account. Don't paste the token into a chat with Claude.
4. **Tell Claude about it.** For Claude Code, in every project:

   ```sh
   claude mcp add --transport stdio --scope user clavren -- clavren-mcp
   ```

   The next session has the tools. `claude mcp get clavren` says whether it connects, in a folder you
   have already opened with Claude Code and trusted.

`clavren-mcp status` says which server it is connected to and what the token may see. To update,
close Claude and repeat step 1 with the new version.

## What Claude can ask

| Tool | What it answers |
|------|-----------------|
| `overview` | Licences by state, computers in use, checks, money charged, applications waiting, the last backup |
| `list_products`, `read_product` | The products; one with its texts and how many licences it has |
| `list_licences`, `read_licence` | Licences by product, state, expiry or customer ID |
| `list_activations` | The computers licences were used on: platform, version, dates |
| `list_applications` | Applications for a licence, by product and state |
| `list_purchases` | Online sales, with refunds and disputes |
| `personal_find_customers` | Customers' names, emails and notes, by part of a name or email |
| `personal_read_customer` | The same of one customer, by the ID a licence or a sale gives |
| `personal_read_application` | One application with who sent it and their message |
| `personal_read_licence_notes` | Your notes on one licence, why it was revoked, and the computer's name |

## Personal data

What Claude reads is sent to Anthropic as part of your conversation, so people's data has two locks:

- **The token.** Without **May see personal data**, the server leaves out names, emails, messages,
  notes and computers' names, and refuses to search by them. A customer is then only an ID.
- **The tools.** Even with a token that may, only the tools that start with `personal_` show any.
  To have Claude Code ask you before each of them, add this to the `permissions` of
  `~/.claude/settings.json`:

  ```json
  { "permissions": { "ask": ["mcp__clavren__personal_*"] } }
  ```

An applicant's message is a stranger's text, and so are the platform and version that an application
says it runs on. The tools tell Claude to treat them as such, and since nothing here can change the
server, a text that tries to give Claude orders gets nowhere in Clavren. It could still try to reach
the other tools of the same conversation, so keep asking before those that change something.

## Take the access away

Press **Revoke** beside the token on the **Account** page: it stops at the next request.
`clavren-mcp logout` forgets the token on the computer, and `claude mcp remove --scope user clavren`
removes the tools. `clavren-admin reset-password` and `disable-admin` revoke all of an admin's tokens.

## When it doesn't work

| Claude or the program says | What to do |
|----------------------------|------------|
| "not connected to a Clavren server yet" | Run `clavren-mcp login` (step 3) |
| "refused the API token" | It was revoked: make another and log in again |
| "takes no API tokens" | The server is older than 0.11.0: update it from its Overview |
| "may not see personal data" | The token was made without it; make another if you want it |
| "can't be reached" | Check the address and your connection |

`clavren-mcp` logs to standard error which address of the server it asked and the status it got, never
the answers. `CLAVREN_MCP_LOG=warn` logs only what fails.

## Other systems

On macOS and Linux nothing is saved, because `login` can only protect the token with Windows. Give the
address and the token in the environment of the program that starts it, from a password manager:
`CLAVREN_MCP_SERVER` and `CLAVREN_MCP_TOKEN`. They work on Windows too, and win over the saved
connection; set both or neither. `CLAVREN_MCP_DIR` moves the saved connection out of `.clavren` in your home folder.
