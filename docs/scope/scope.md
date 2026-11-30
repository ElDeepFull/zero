# Scope: Zéro — Réseau social zéro-confiance, zéro-métadonnées

Un réseau social de **publication publique** avec interface type Facebook/Twitter/TikTok, où **le contenu publié est public par définition, mais le graphe social, la lecture et les messages privés ne le sont pas**.

**Promesse de sécurité, formulée comme un test.** Le produit doit rendre impossible ce scénario : l'État lit un post public, veut arrêter son auteur, et demande à la plateforme « qui est ce compte ? ». La plateforme ne doit **rien avoir à répondre** : ni numéro de téléphone, ni email, ni IP de publication, ni IP de lecture, ni identifiant d'appareil stable, ni moyen de paiement rattaché. L'État peut lire le contenu, puisqu'il est public. Il ne doit pas pouvoir remonter du contenu à une personne.

Ce que cela exige, canal par canal :

| Canal d'attribution | Exigence | Pourquoi c'est le canal réel |
|---|---|---|
| Inscription | aucune PII, aucune vérification par téléphone ou email | c'est le premier point de réquisition sur Facebook, VK, TikTok |
| Publication | l'IP de l'auteur ne doit pas être vue par un relais | une IP = un abonné = un nom, via le fournisseur d'accès |
| Lecture | l'IP du lecteur ne doit pas être vue par un relais | le profilage de lecture est la deuxième moitié du pistage |
| Notifications | aucun identifiant d'appareil stable chez un fournisseur de push | un jeton APNs/FCM relie un appareil, pas un anonyme |
| Distribution | téléchargement de l'app non rattaché à un compte nominatif | un store qui sait qui a installé l'app est un canal d'attribution |
| Paiement | aucun moyen de paiement rattaché à un compte | contrairement à ce qu'on croit, le paiement est un identifiant civil |
| Saisie d'appareil | stockage local chiffré, clé dans l'enclave, verrouillage | c'est ainsi qu'un État atteint un compte pseudonyme |

**Hors de portée, et il faut le dire.** Un auteur qui se désigne lui-même par ce qu'il écrit (« je suis le maire de X »). Aucune cryptographie ne protège de ça, et prétendre le contraire serait malhonnête.

Architecture : relais aveugles + clients de confiance. Identité : username + QR/Link + PSI optionnel. Aucune PII requise.

**Build approach:** Tracer Bullet (thin end-to-end thread through every layer first, then thicken)
**Workflow:** GA (check verify → test → check review → document after develop)

> These are recommendations to keep your build orderly, not requirements. Skip anything that does not fit. You decide when a feature is `done`.

## At a glance

| # | Feature | Phase | Status |
|---|---------|-------|--------|
| 1 | Cryptographic foundations & protocols | Foundation | in-progress |
| 2 | Anonymous transport & blind relays | Foundation | in-progress |
| 3 | Identity & private contact discovery (PSI) | Foundation | planned |
| 4 | Client core: sync, storage, crypto engine | Foundation | planned |
| 5 | Client shell, navigation & design system | Foundation | planned |
| 6 | Public content model, feed & private graph | Slice 1 | planned |
| 7 | Messaging & groups (Signal-style) | Slice 1 | planned |
| 8 | Short-form video (TikTok-style, encrypted) | Slice 2 | planned |
| 9 | Notifications & background sync | Slice 2 | planned |
| 10 | Moderation & safety (client-side, encrypted) | Slice 3 | planned |
| 11 | Distribution & reproducible builds | Slice 3 | planned |
| … | … | … | … |

## Foundations

### 1. Cryptographic foundations & protocols · in-progress
Define every primitive, protocol, and key hierarchy. No crypto decisions left to implementation.
**Done when:** spec documents all primitives (AEAD, KEM, signatures, VRF, PSI, ratchet), key hierarchy, domain separation, and post-quantum readiness; spec accepted; implementable by any competent engineer.
- [x] Design it (spec): `/architect cryptographic foundations & protocols`
- [ ] Build it: `/develop cryptographic foundations & protocols`
   - [x] Primitive constants, domain separation tags, shared sizes (Rust)
   - [x] Hybrid KEM `X25519 || ML-KEM-768` with RFC 9180 style combine (16 tests green)
   - [x] HKDF-SHA256 + BLAKE3 + secret combining
   - [x] ChaCha20-Poly1305 AEAD with domain bound AAD (10 tests)
   - [x] Composite signatures `Ed25519 || ML-DSA-65`, no short circuit (10 tests)
   - [x] Key hierarchy: MIK, certified DPK, device certificates, KeyStore trait (11 tests)
   - [x] Backup: Shamir 3 of 5 with Argon2id sealed shards (6 tests)
   - [ ] Prekey bundle generation (SPK/OPK) + platform keystore implementations
   - [ ] X3DH/PQXDH session initiation with hybrid DH
   - [ ] Double Ratchet (send/receive chains, ratchet step, header format)
   - [ ] PSI OPRF (RFC 9497) client and server
   - [ ] Protobuf mapping wired into Rust types
   - [ ] NIST ACVP vectors + cross language test vectors (TS/Swift/Kotlin)
   - [ ] Formal verification (ProVerif/Tamarin) for X3DH + Double Ratchet + PSI
- [ ] Verify it: `/check verify cryptographic foundations & protocols`
- [ ] Test it: `/test cryptographic foundations & protocols`
- [ ] Review it: `/check review cryptographic foundations & protocols`
- [ ] Document it: `/document cryptographic foundations & protocols`
Spec 0001 · code in `zero/crypto-core/`

### 2. Anonymous transport & blind relays · in-progress
**The requirement is not "the relay cannot read the content", it is "no hop learns both who and what".** A relay that stores opaque blobs but sees the submitter's IP has already failed: that IP is the subpoena answer. Publication, reads and direct messages must travel over a transport where the author's and reader's IP is unknown to the relay, and where an ISP cannot tell that the user runs Zéro at all. Following is local state, so it emits nothing.
**Done when:** spec defines the transport, the unlinkability property claimed and against which observer, padding and isolation strategy, latency budget per operation class, address-less rate limiting, relay discovery, and the explicit residual risks; spec accepted.
- [x] Design it (spec): `/architect anonymous transport & blind relays`
- [ ] Build it: `/develop anonymous transport & blind relays`
   - [x] `zero/transport`: egress trait, 5 isolation classes, no fallback path (AC-1, AC-6)
   - [x] Arti implementation: Tor client, per class isolation tokens, bounded response framing
   - [x] Toolchain pinned, container images, one command per task (reproducibility)
   - [ ] Pluggable transports: vanilla, obfs4, snowflake, webtunnel + offline state (AC-7)
   - [x] Padding classes S/M/L enforced by exact-size storage (AC-5, client padding pending)
   - [x] Handles: public bundles + rotating DM delivery tags (AC-9, AC-10)
   - [x] Proof of work token + per handle quotas (AC-8)
   - [x] `zero/relay`: blob store, TTL, no logs, schema policed by architecture tests (AC-2)
   - [ ] Local follow list with zero egress on follow (AC-3, AC-4)
   - [ ] Video policy: 480p, 15 s, tap to play (AC-11)
   - [ ] Latency benchmarks on reference device (AC-12)
   - [ ] Threat model test suite (AC-1..AC-10)
- [ ] Verify it: `/check verify anonymous transport & blind relays`
- [ ] Test it: `/test anonymous transport & blind relays`
- [ ] Review it: `/check review anonymous transport & blind relays`
- [ ] Document it: `/document anonymous transport & blind relays`
Spec 0002 · code in `zero/transport/`, `zero/relay/`

### 3. Identity & private contact discovery (PSI) · needs a decision
Username (human-readable) + public key binding. QR/Link share. Optional PSI for contact discovery — server learns nothing.
**Done when:** spec defines username registry (decentralized, anti-squatting), key binding, PSI protocol (OPPRF/EC-DH based), QR/Link format, and recovery; spec accepted.
- [ ] Design it (spec): `/architect identity & private contact discovery (PSI)`

### 4. Client core: sync, storage, crypto engine · needs a decision
Local-first encrypted storage (SQLCipher/Realm/OPFS), background sync engine, crypto library (Rust/WASM), key management (secure enclave/Keystore).
**Done when:** spec defines data models, sync protocol (CRDT/log-based), storage schema, crypto API boundaries, platform key storage; spec accepted.
- [ ] Design it (spec): `/architect client core: sync, storage, crypto engine`

### 5. Client shell, navigation & design system · needs a decision
Choose the app framework, the navigation model, and the visual foundation, so every screen after this one is built once against a real design system rather than improvised per feature.
**Done when:** the framework decision is recorded in a spec, the shell runs on iOS, Android and desktop from one codebase, and `design.md` defines type, color, spacing, motion, and the accessibility baseline.
- [ ] Design it (spec): `/architect client shell, navigation & design system`

## Slice 1: Core social loop (MVP)

### 6. Public content model, feed & private graph · needs a decision
Reverse-chronological feed of public posts from followed accounts. **Posts are public and signed, not confidential**: authenticity comes from the DIK signature, so a relay can serve one cacheable blob to every reader. **Following is local state with no network message at all** (see spec 0002): the graph exists only in the reader's database, so there is nothing to intercept, subpoena, or enumerate, and there is no follower counter. No algorithmic ranking in v1.
**Done when:** user can publish text and images, follow and unfollow, and read a chronological feed; post integrity verifiable offline from the signature; following produces zero network traffic; spec accepted; builds on specs 1 and 2 (and 5 for the shell).
- [ ] Design it (spec): `/architect feed & social graph (encrypted)`

### 7. Messaging & groups (Signal-style) · needs a decision
1:1 and group messaging with Double Ratchet + X3DH. Sealed sender. Message reactions, replies, threads. Disappearing messages.
**Done when:** user can message contacts, create groups, send media; all Signal security properties; spec accepted; builds on specs 1-4.
- [ ] Design it (spec): `/architect messaging & groups (Signal-style)`

## Slice 2: Rich media & realtime

### 8. Short-form video (TikTok-style, encrypted) · needs a decision
Vertical video feed, swipe navigation, likes/comments/shares encrypted. Adaptive streaming (HLS/DASH) over blind relays. Client-side compression.
**Done when:** user can record/upload/watch 15-60s videos; feed loads smoothly; all video metadata + interactions encrypted; spec accepted; builds on specs 1-5.
- [ ] Design it (spec): `/architect short-form video (TikTok-style, encrypted)`

### 9. Notifications & background sync · needs a decision
Push notifications without metadata leakage (encrypted payload via APNs/FCM/WebPush, or relay-based polling). Background sync for messages/feed.
**Done when:** notifications deliver reliably; zero metadata to push providers; background refresh works; spec accepted; builds on specs 1-4.
- [ ] Design it (spec): `/architect notifications & background sync`

## Slice 3: Safety, distribution, hardening

### 10. Moderation & safety (client-side, encrypted) · needs a decision
Client-side content filtering (CSAM hash matching, keyword, ML), user reporting (encrypted), shadow-banning via encrypted graph, appeal flow. No central moderation view.
**Done when:** spec defines client-side detection, reporting flow, encrypted appeal, false-positive mitigation; spec accepted; builds on specs 1-5.
- [ ] Design it (spec): `/architect moderation & safety (client-side, encrypted)`

### 11. Distribution & reproducible builds · needs a decision
App Store / Play Store / F-Droid / direct APK/IPA. Reproducible builds (Bazel/Nix). Binary transparency log. Code signing with hardware keys. Auto-update via signed releases.
**Done when:** reproducible build verified; binary transparency log published; distribution channels configured; spec accepted.
- [ ] Design it (spec): `/architect distribution & reproducible builds`

## Deferred
Out of scope for current build pass, kept so the plan stays honest.
- **Monetization / creator economy**: tips, subscriptions, NFTs · needs a decision · GA
- **Analytics / insights**: privacy-preserving aggregated stats · needs a decision · GA
- **Cross-posting / federation**: Nostr/ActivityPub bridges · needs a decision
- **Desktop / Web clients**: Electron/Tauri + WebAssembly crypto · needs a decision
- **Hardware security module integration**: YubiKey / Nitrokey for key backup · needs a decision
- **Post-quantum migration**: hybrid KEM rollout · needs a decision

## Legend

**The decision box.** Every feature carries exactly one, the sub-task whose label ends with `(spec)`. Its wording varies (`Design it (spec)` normally, `Decide the stack (spec)` on Stack & architecture). Skills locate it by that `(spec)` suffix.

**Feature lifecycle**:

| State | Set by | The feature shows |
|---|---|---|
| `planned` · needs a decision | scope | one box: `Design it (spec): /architect <feature>` |
| `in-progress` (designed) | **architect at spec capture** | `Design it` ticked; spec linked; `Build it: /develop <feature>` + **2-5 milestones**; tier's closing boxes (`Verify it` Alpha+, `Test it` Beta+, `Review it` + `Document it` GA); follow-ups enrolled |
| `in-progress` (building) | develop | milestone sub-boxes tick one by one; code pointer filled |
| `in-progress` (verified) | check verify | `Build it` + milestones ticked; `Verify it` ticked |
| `done` | **you, when you decide** | boxes you ran ticked, skipped ones marked skipped; tier's last stage suggested point to call done; sync captures conventions |

- **Next step** = first unticked box (always a command or tracked milestone)
- **needs a decision** = run `/architect` first; otherwise straight to `/develop` (or `/audit` for standards & tooling). Tag drops once spec captured.
- **Atomic build tasks live in the spec's `## Build plan`, not here** — scope carries only milestone rollup.
- **Status**: `planned` → `in-progress` → `done`, plus `existing` (pre-workflow) and `dropped` (de-scoped, kept for history).
- **Approach tag** beside heading (e.g. `· Facade`) overrides project default for that feature.
- **Workflow tier tag** beside heading (e.g. `· GA`, `· Prototype`) sets that feature's rigor.
- **Pointer line** (`spec <n> · code in <path>`): spec link added by architect, code path by develop.

## Completion report block

```
## /scope plan · Zéro — Réseau social zéro-confiance, zéro-métadonnées

**10 features planned (0 already on scope, 5 deferred), build approach Tracer Bullet, workflow GA.**
Next: /clear, then `/architect cryptographic foundations & protocols`
Heads up: Foundation phase has 4 interdependent crypto specs — do them in order (1→2→3→4) or as one umbrella spec.
Scope written to docs/scope/scope.md.
```