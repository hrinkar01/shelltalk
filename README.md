# ShellTalk

Terminal-first, peer-to-peer, end-to-end encrypted messenger in Rust. No accounts, no central storage server; relays are untrusted connectivity plumbing.

> **WARNING: Not audited, not for protecting lives.**  
> ShellTalk is a learning project and has not been security audited. Use it for learning and for fun, not for protecting lives.

## Scope Lock (v0.1.0)
- **In scope:** One-to-one text only; Path A cryptography (`vodozemac`); invite cards exchanged by copy-paste; delivered receipts only (read receipts off); primary OS only; sender-side Courier daemon while OS session is awake.
- **Out of scope:** Groups, attachments/files, multi-device, account recovery, web/mobile UI, QR/LAN discovery, Path B cryptography.

## 14-Day Sprint Tracklist

- [x] **Day 0 — Pre-Flight: Lock Choices & Repository (2 h)**  
  Decisions recorded; repo builds; `iroh` local echo works; no secrets in Git.
- [ ] **Day 1 — Skeleton, Identity & Vault**  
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
