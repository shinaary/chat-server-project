# Phase 2 — Real Protocol, Auth, DM and Groups

## What changed compared to Phase 1?
- Instead of raw text messages, the client and server now speak a
  **JSON protocol** (`Request`/`Response` in `src/protocol.rs`).
- Code is now shared between server and client: `src/lib.rs` and the
  modules `auth`, `commands`, `errors`, `models`, `protocol`, `state` —
  these are used by both `server` and `client` (especially
  `protocol.rs`, so both sides agree on exactly one message shape).
- Passwords are hashed with `sha2` + a random salt, not stored as
  plain text.
- Private chat (DM) and groups (with real broadcast across multiple
  clients) were added.

## New `src` folder layout
```
src/
  lib.rs          just exports the modules
  auth.rs         password hashing
  errors.rs       AppError
  models.rs       UserRecord, Room
  protocol.rs     Request/Response (shared protocol)
  state.rs        AppState (shared server state)
  commands.rs     logic for handling each request
  bin/
    server.rs     server entry point
    client.rs     client entry point
```

## How to test it (at least 3 terminals needed)
Terminal 1 — server:
```
cargo run --bin server
```

Terminal 2 — first client:
```
cargo run --bin client
```
```
/register ali 1234
/login ali 1234
/creategroup friends
/rooms
```

Terminal 3 — second client (a separate user):
```
cargo run --bin client
```
```
/register sara 5678
/login sara 5678
/join 1
/group 1 hello everyone
```

Go back to the first client's terminal (ali) — you should see sara's
message appear **in real time**, without doing anything yourself. This
shows that broadcast actually works.

For a private message:
```
/dm sara private hello
```

## Known limitation of this phase (intentional)
No data is persisted to disk yet — if you restart the server, all
users and groups are lost. This was left intentionally for Phase 4
(persistent storage with JSON) so the phases don't get mixed together.

Also, if the user you want to DM isn't online, the message is dropped
(since message history isn't stored yet) — this is also solved in
Phase 4.

## Ready for the defense: a few important "why"s for this phase
- Why does each connection have its own `mpsc::channel`? Because
  writing to a single TCP socket must only happen from one place; if
  both the reader task and other tasks (when another user sends you a
  message) tried to write to the socket directly at the same time, the
  data would get mixed up. The message queue solves this.
- Why `RwLock` instead of `Mutex`? Because operations like `ListRooms`
  only read, they don't write; `RwLock` lets multiple readers work at
  the same time and only makes writers wait for each other.
- Why do we release the lock before an `await`? Because holding a
  synchronous lock across an async operation (like sending a message)
  could block the entire server for every other connection.

## Next step
Once you've tested it and it works, commit (suggestion: a few separate
commits for `protocol+auth`, `group chat`, `direct message` — not just
one) and let's move on to Phase 3 (channels and permission management).
