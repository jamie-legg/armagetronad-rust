# Security

## Reporting
Please do not open a public issue for a security problem. Use **Report a vulnerability** on the repository's Security tab;
only the maintainers see it. Say which build, what a server, map or plugin has to send, and what happens then.
Only the newest version gets fixes.

## What counts
The client treats game servers, the server list, maps and plugins as untrusted. None of them should be able to run code outside
the plugin sandbox, read or write files other than their own, change your settings, learn your password, reach
addresses on your own network from a public server, or crash the game.

## Known limits
These come from the game's protocol or were chosen, and are not news:

- The protocol is not encrypted. Chat, names and game data travel in the open, and maps come over plain http.
- Logins use MD5, as the servers expect. The password itself is never sent, but whoever sees or asks for an answer can guess at a weak
  one. Use a password you use nowhere else.
- A server chooses which user name and method it asks for. If you kept a password for that pair, the client answers by itself; the answer is
  tied to the server's address, except with the oldest method (`bmd5`).
- Kept passwords are stored as hashes in `user.cfg`, and that hash is enough to log in. Do not share the file.
- Maps are kept by name for all servers, so the first server to send a map decides what is kept under that name.
- A plugin that was allowed both chat and the web can send your chat elsewhere. The game shows what a plugin asks for before it is switched on.
- Windows builds are not code-signed.
