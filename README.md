# ShellTalk

Terminal-first, peer-to-peer, end-to-end encrypted messenger in Rust. No accounts, no central storage server; relays are untrusted connectivity plumbing.

## Scope Lock (v0.1.0)
- **In scope:** One-to-one text only; Path A cryptography (`vodozemac`); invite cards exchanged by copy-paste; delivered receipts only (read receipts off); primary OS only; sender-side Courier daemon while OS session is awake.
- **Out of scope:** Groups, attachments/files, multi-device, account recovery, web/mobile UI, QR/LAN discovery, Path B cryptography.

## 14-Day Sprint Tracklist

- [x] **Day 0 — Pre-Flight: Lock Choices & Repository (2 h)**  
  Decisions recorded; repo builds; `iroh` local echo works; no secrets in Git.
- [x] **Day 1 — Skeleton, Identity & Vault**  
  Encrypted identity created, unlocked, locked, and quit cleanly; wrong passphrase fails closed.
- [ ] **Day 2 — Protocol, Store & State Machines**  
  Versioned bounded codecs, SQLite schema with migrations, pure transitions and tests.
- [ ] **Day 3 — Crypto Sessions & Trust**  
  Two identities exchange encrypted messages in-process; adversarial cases fail closed.
- [ ] **Day 4 — Transport, Invite Cards & Presence**  
  Two networks connect by invite card; identity proven before online; reconnect and cleanup pass.
- [ ] **Day 5 — Online Messaging & Timeline**  
  Chat end-to-end across networks; receipts, dedup, persistence, key-change warning, nonblocking UI.
- [ ] **Day 6 — Courier & Durable Outbox**  
  Offline message delivered automatically after TUI closes; survives kills and reboot; lock stops Courier.
- [ ] **Day 7 — Week-One Gate & Repair**  
  Both delivery flows demonstrated from two networks; gaps cut or scheduled; architecture frozen.
- [ ] **Day 8 — Delivery Policy & Edge Cases**  
  Size cap, queue caps, TTL, expiry, ordering, dedup, and receipt rule pass under a fake clock.
- [ ] **Day 9 — TUI Completeness & Honest Copy**  
  All screens keyboard-only; every state distinct; status bar and failure messages truthful.
- [ ] **Day 10 — Hardening, Fuzz Smoke & Budgets**  
  Fuzz smoke clean, flood bounded, logs sanitized, `cargo audit` clean or documented, budgets measured.
- [ ] **Day 11 — Failure Lab, Part One**  
  First half of Failure Lab matrix passes on two real machines across two networks with evidence.
- [ ] **Day 12 — Failure Lab, Part Two & Feature Freeze**  
  Full matrix passes; no critical or data-loss defect; features frozen.
- [ ] **Day 13 — Docs, Release Build & Demo**  
  Clean checkout reaches first message by README alone; release built; demo recorded; `v0.1.0-rc` tagged.
- [ ] **Day 14 — Fresh-Eyes Test, Tag & Retrospective**  
  Section 12 sign-off complete; `v0.1.0` tagged; retrospective written; repo clean.

## Future Additions (Post-v0.1.0)

Everything below is intentionally **outside the v0.1.0 scope lock**. It is a parking lot for later releases, not permission to expand the sprint. Each item still has to respect the ShellTalk rule: no accounts, no central storage server, and no comfortable lies about delivery.

### 1. Group chats

Start with **small, owner-managed text groups** (about 2–8 members) using Path A group-session primitives (Megolm/sender-key style):

- Closed groups created by invite; one owner manages membership; no admins, owner transfer, or concurrent membership changes in the first cut.
- Group session keys are shared over existing pairwise encrypted channels and **rotated on every add/remove** and periodically.
- New members do **not** receive old history. Removal cancels queued messages for that member on the sender's side; already-delivered messages cannot be recalled.
- Per-member delivery state; never show a single “Delivered” unless all required acknowledgements exist. A detail view should show “Delivered to 2 of 3”.
- Group fingerprint bound to group ID, epoch, and member identity keys; warn on membership or identity-key changes.
- Text only; **no group files, no read receipts, no group admin transfer** in the first group release.

Known limits to document: offline group delivery still depends on the sender's Courier being awake (there is no server holding Alice's message for Bob); a member can still share a group key or screenshot messages. MLS (RFC 9420) is a later, stronger option, but it needs an ordered membership-commit mechanism that a serverless design must provide explicitly.

### 2. Sending files

Keep the control path and data path separate. Send an encrypted offer/manifest through the normal message queue, then transfer chunks directly over iroh's blob or stream facilities while both peers are reachable.

- Per-file random key; chunked AEAD encryption with unique nonces; bind file ID, chunk index, and manifest into authentication.
- Encrypt filename, media type, and manifest metadata too.
- Sender's Courier stores the encrypted blob until complete delivery or expiry; sender disk usage counts against quotas.
- Separate per-file cap, per-peer byte quota, and global quota. Refuse visibly when full; never silently delete old items.
- Explicit recipient acceptance before download; quarantine partial downloads, verify the whole-file hash, then atomically move into place with a sanitized filename.
- Pause/resume/cancel, resume from verified chunks, bounded concurrent transfers, backpressure, and progress that is accurate.
- Never auto-open attachments. “Transfer complete” only after verification; “downloaded” and “opened” are separate states.
- First cut: **1:1 only**, modest file-size cap, resumable transfer, sender-side TTL, no group files.

Group files come later: one blob may serve several recipients, but membership changes and key rotation make “who may still download this?” a separate design problem.

### 3. Useful small additions

- **QR invite cards:** another encoding of the same signed invite card; crypto stays identical. A photographed QR code is still a shareable invite, not a secret.
- **Local notifications:** “New message from Alice” with no message body by default. Without a server, notifications only work while the Courier is running; do not imply push notifications.
- **Contact blocking:** a local policy that drops or refuses contact. Prefer silence and eventual expiry over a fake delivery error.
- **Configurable retention and TTL:** visible expiry, clear deletion behaviour, no silent extension.
- **Encrypted backup and restore:** back up identity and optionally history. Restore should behave like a **move**, not a clone: copying live session state to a second machine forks the ratchet. Retire the old device and re-establish sessions.
- **Opt-in read receipts:** per-contact, off by default, generated only when the conversation is actually focused and rendered. Leave off in groups; they leak attention patterns.

### 4. Features that need careful semantics

- **Message edits and deletions:** an edit is a signed revision referencing the original message ID; a deletion is a local tombstone. Neither can erase a copy already delivered. Do not call it “unsend”.
- **Disappearing messages:** a cooperative client-side timer, not an enforceable guarantee; the recipient's client can keep a copy.
- **Search and export:** useful, but a plaintext search index or export changes what is stored on disk. Decide that trade-off explicitly.

### 5. Larger, later work

- **Unattended Courier:** run at login and survive lock/reboot using a separate delivery-only credential that can release sealed envelopes, queue incoming envelopes, and validate receipts without decrypting message bodies or history. It would still expose queue/contact metadata. Treat this as its own release with a new threat model; the hard part is giving the process a credential that survives reboot without also giving a thief your history.
- **Multi-device:** needs per-device keys, device linking, history sync, and revocation. Copying the vault between machines is not multi-device.
- **Voice and video:** real-time media over QUIC is a different product; terminal UX, latency, relay bandwidth, and background operation all become major problems.
- **Post-quantum or metadata-resistant messaging:** research-level work. Current ShellTalk protects message content, not who is talking to whom or when.

### 6. Explicitly avoid (for now)

- Cloud history backup or server-side push notifications.
- Auto-downloading attachments or automatic link previews that fetch remote content.
- “Delete for everyone” claims without recipient cooperation.
- Any feature that requires a central account, central message store, or dishonest delivery state.

### Suggested future sequence

| Release | Theme | Why |
|---|---|---|
| `v0.1.x` | QR invites, local notifications, blocking, encrypted backup, TTL controls, opt-in 1:1 read receipts | Low protocol risk; improves daily use |
| `v0.2.0` | 1:1 file transfer | Contained protocol change; builds storage and streaming discipline |
| `v0.3.0` | Unattended Courier with limited delivery credential | Fixes the biggest reliability limitation before groups multiply offline cases |
| `v0.4.0` | Small, owner-managed text groups | Strong feature, but more credible once delivery is more dependable |
| Later | Group files, multi-device, voice/video, MLS, post-quantum/metadata work | Each needs its own design and threat model |

If reliable overnight “send it and forget it” delivery is the core promise, swap `v0.2.0` and `v0.3.0`: unattended Courier should come before files.
