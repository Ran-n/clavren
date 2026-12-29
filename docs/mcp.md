<!--
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 00:10:09.900554
+ Revised: 	2026/12/29 14:27:01.430127
-->

# Clavren — Connecting Claude

[README](../README.md) · [Spec](spec.md) · [API](api.md) · [Client integration](client-integration.md) · [Deployment](deployment.md) · **Connecting Claude** · [Backup and recovery](backup-and-recovery.md) · [Development](development.md) · [Design decisions](design-decisions.md)

`clavren-mcp` lets Claude use your Clavren server, so you can ask it things like "how many licences
did I sell this month?" or, if you allow it, tell it "make a licence for Ana". It is an
[MCP](https://modelcontextprotocol.io/) server: a small program Claude starts on your computer, which
asks your Clavren server on its behalf.

By default it **only reads**, and never sees a licence key. With a token you make for it, it can also
[make changes](#making-changes), and Claude Code asks you before each one.

---

## Set it up

You need a Clavren server of version 0.12.0 or newer, [Rust](https://rustup.rs/) to build the
program, and Windows, which protects the saved token ([other systems](#other-systems)).

1. **Install the program** (`X.Y.Z` is your server's version):

   ```sh
   cargo install --locked --git https://github.com/Ran-n/clavren --tag vX.Y.Z clavren-mcp
   ```

2. **Make a token.** In the dashboard, on the **Account** page, under **API tokens**, press **Make a
   token**. Name it after the program, such as "Claude". Leave **May see personal data** unticked unless
   you want Claude to look people up ([below](#personal-data)), and **May make changes** unless you want it
   to [change things](#making-changes), which brings personal data with it. Copy the token: it is shown once.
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

## Making changes

A token made with **May make changes** ticked also opens these tools:

| Tool | What it does |
|------|--------------|
| `change_create_product`, `change_edit_product`, `change_product_logo`, `change_delete_product` | Products, with their price, trial, texts and logo |
| `change_issue_licences`, `change_edit_licences`, `change_revoke_licences`, `change_delete_licences` | Licences: up to 1,000 at once to issue or edit, 100 to revoke or delete |
| `change_free_licence`, `change_end_activation` | Frees a licence, or one computer, so the key works on another |
| `change_create_customer`, `change_edit_customer`, `change_delete_customer` | Customers |
| `change_approve_application`, `change_reject_applications`, `change_delete_applications` | Applications for a licence |
| `keys_hand_over` | Puts keys on your clipboard or in a file |
| `keys_show_in_chat` | Shows one key in the conversation |

- **You approve each one.** Every one of these tools tells Claude Code to ask you before each call, with a
  sentence that says what will change and the exact values. Allowing the tool in your settings, or auto
  mode, doesn't skip the question. Read it before you say yes: a stranger's message that Claude has read
  could try to have it ask for something you didn't want. The sentence is Claude's, but the values are what
  happens. What can't be undone also names the product and the people, and so does giving a licence to
  someone; nothing is done unless the server's records match. For the rest you only see an ID beside the
  sentence: which licence is edited or freed, which activation ends, which customer is edited, and whose
  key is handed over or shown. Other programs than Claude Code may not ask;
  give them a token that only reads. Whether Claude Code still asks with its permission checks bypassed
  (`--dangerously-skip-permissions`) hasn't been tried: don't use such a token that way.
- **Keys don't reach Claude.** One key goes to your clipboard, marked to be left out of clipboard histories, and several go to a file in
  `Clavren keys`, in your home folder. Delete the file when you have used it: the keys in it are readable.
  Say "file" or "clipboard" to choose. Claude only sees a key if you ask it to show one in the chat, and
  then the key goes to Anthropic with your conversation.
- **Your account stays yours.** No tool or token can touch your password, authenticator, devices or tokens,
  or update the server. Those are only on the dashboard, and so are the audit log and the backups.
- **It is written down.** The audit log shows each change as yours "through" the token's name, and each
  key handed over.

Whoever has such a token can do all this without Claude and without being asked, so treat it as a password.

## Personal data

What Claude reads is sent to Anthropic as part of your conversation, so people's data has two locks:

- **The token.** Without **May see personal data**, the server leaves out names, emails, messages,
  notes and computers' names, and refuses to search by them. A customer is then only an ID.
  A token that makes changes always sees it, because Claude has to tell you whom a change is about.
- **The tools.** Even with a token that may, only the tools that start with `personal_` show any.
  To have Claude Code ask you before each of them, add this to the `permissions` of
  `~/.claude/settings.json`:

  ```json
  { "permissions": { "ask": ["mcp__clavren__personal_*"] } }
  ```

An applicant's message is a stranger's text, and so are the platform and version that an application
says it runs on. The tools tell Claude to treat them as such. A text that tries to give Claude orders
still can't change anything in Clavren without your yes. It could also try to reach the other tools of
the same conversation, so keep asking before those that change something.

## Take the access away

Press **Revoke** beside the token on the **Account** page: it stops at the next request.
`clavren-mcp logout` forgets the token on the computer, and `claude mcp remove --scope user clavren`
removes the tools. `clavren-admin reset-password` and `disable-admin` revoke all of an admin's tokens.

## When it doesn't work

| Claude or the program says | What to do |
|----------------------------|------------|
| "not connected to a Clavren server yet" | Run `clavren-mcp login` (step 3) |
| "refused the API token" | It was revoked: make another and log in again |
| "this API token only reads" | Make one with **May make changes** ticked, on a server of version 0.12.0 or newer, and log in again |
| "may or may not have been made" | The connection broke or the server gave up during a change. Ask Claude to look before it tries again |
| "the change was made, but" | It was done; only the answer couldn't be read. Don't repeat it: ask Claude to look, and install the `clavren-mcp` of the server's version |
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

`CLAVREN_MCP_KEYS_DIR` is the folder for files of keys, instead of `Clavren keys` in your home folder.

On Linux a key on the clipboard may be gone once Claude Code closes: paste it before.
