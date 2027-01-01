# Device sync (PC ↔ phone)

rciv can sync your library between the desktop app and an Android phone over your local network.

## How sync works

- The desktop app runs an `axum` server (`POST /sync`, default port `47800`, bearer pairing token
  in the OS keychain) while it is open.
- The phone uses the Rust `reqwest` client via **Settings → Device sync**.
- Rows merge with deterministic UUIDv5 IDs for independently created rows (entries, tags,
  collection edges, list items, entry/media tags) and last-write-wins by `updated_at` in one
  transaction with deferred foreign keys.
- Every table except local `meta` syncs, including all `media` rows and soft deletes.
  `sync-merged` tells open screens to reload.
- Plain HTTP on trusted networks only; keep both devices on automatic time.
- JSON backup export remains separate (sync is not a backup).

## Setup

1. Open **Settings** on the desktop. Under **Device sync** you'll see the PC's LAN address, port
   (default `47800`) and pairing token.
2. On the phone, open **Settings → Device sync**, enter the address, port and token, tap **Save
   connection**, then **Sync now**.
3. The first sync copies the whole library; later syncs send/receive only rows changed since the
   last successful sync. The sync server runs only while the desktop app is open.
4. The PC's Device sync section shows the last phone that connected (name and last sync time).

Plain HTTP, same local network only. If the phone can't connect, allow the port through the desktop
firewall. On Linux with ufw, prefer restricting it to your LAN subnet rather than opening it to
every network:

```bash
sudo ufw allow from 192.168.0.0/24 to any port 47800 proto tcp
```

Use your own subnet if it differs. To remove the rule again when you no longer need sync:

```bash
sudo ufw delete allow from 192.168.0.0/24 to any port 47800 proto tcp
```

If you used the broader `sudo ufw allow 47800/tcp`, remove it with
`sudo ufw delete allow 47800/tcp`. Check rules with `sudo ufw status numbered`.

Never port-forward this port on your router. Keep both devices on automatic time (conflicts resolve
by device clock).

## Upgrading from old builds

Delete the old `rciv.db` (`~/.local/share/dev.rciv.app/` on Linux) if you used a build from before
deterministic sync IDs existed.
