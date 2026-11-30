# 0002. Anonymous transport & blind relays

**Date**: 2026-11-15
**Status**: Proposed

## Summary

This spec defines how Zéro carries traffic so that no infrastructure component can answer the question "who is this account?". Everything a device sends or receives travels over an embedded Tor client (Arti) with per operation class circuit isolation, through relays that store opaque padded blobs addressed by capability handles and keep no request logs. Following is local state only: the network never learns who follows whom, because no message is sent when you follow someone. There is no direct connection fallback, ever.

## Context

The product threat model is operational, not abstract: an adversary reads a public post, wants to arrest its author, and asks the platform "who is this account?". On mainstream platforms that question has an answer within minutes, because signup, publication, reads, notifications, distribution and payment each leave a link from account to person. This spec closes the link at the network layer: publication and read traffic must not reveal an IP to the relay, and the relay must hold no record that could be subpoenaed.

The engineering constraint that shapes every choice: an anonymity network either works completely or it is worthless. A silent fallback to a direct connection on a flaky network destroys the entire product promise for exactly the user who needs it, at exactly the moment they need it. That single rule (no fallback) drives the transport design, the offline UX, and the test strategy.

The second constraint is honesty about residual risk. Tor mitigates but does not solve traffic correlation by a global passive adversary. Video bandwidth does not fit a low latency anonymity network. iOS background execution is controlled by the OS, not by us. Each of these is stated as a residual in *Consequences* rather than papered over.

## Requirements

**User stories**:
- As a user, I want the app to work after install without configuring anything, so that anonymity does not require technical literacy.
- As a user, I want my IP never revealed to any server I talk to, so that a leaked or subpoenaed server cannot identify me.
- As a user, I want following an account to be invisible to everyone, so that my interests cannot be mapped.
- As a user whose network blocks Tor, I want the app to try harder rather than quietly leak, so that I am never worse off than before I installed it.

**Acceptance criteria** (the contract):

- **AC-1**: No network egress exists except through the anonymity transport. The shipped binary contains no code path that connects directly to a relay when the circuit is down; the transport layer returns an offline error instead.
- **AC-2**: A relay never receives, stores, or logs the IP of a publisher or reader. The relay accepts connections only from the anonymity transport and its storage schema has no field capable of holding an address.
- **AC-3**: Following or unfollowing an account emits zero network traffic. The follow state lives only in the reader's local database.
- **AC-4**: The network cannot derive the following graph: no relay, no bundle of bundles, and no public artifact encodes an edge between two accounts.
- **AC-5**: Every submitted blob is padded into a fixed size class, and every fetch request is padded to a fixed size, so wire size does not reveal object size.
- **AC-6**: Distinct operation classes (publish, read, direct message, discovery) use distinct circuits. A single relay observes at most one traffic class for a client session.
- **AC-7**: At least two pluggable transports beyond vanilla Tor are implemented for blocked networks, selected automatically with a bounded timeout. When all fail, the app shows an offline state.
- **AC-8**: Submission is rate limited without IPs: a proof of work token is required and verified by the relay, and a per capability quota applies.
- **AC-9**: Public posts are fetched per author per epoch window (default one day), so read requests reveal a followed author, not a specific post.
- **AC-10**: DM inbox handles are not derivable from public keys, so a relay cannot enumerate who receives direct messages.
- **AC-11**: Video is capped at 480p and 15 seconds on the same transport, with no autoplay prefetch.
- **AC-12**: Latency budgets on a reference mid range phone over Tor: publish p95 ≤ 3 s, feed fetch of 20 posts p95 ≤ 5 s, DM send p95 ≤ 3 s.

## Options considered

### Option 1: Embedded Tor (Arti) with circuit isolation

Tor implemented in Rust as a library, linked into the app. Three hop circuits, pluggable transports for blocking, isolation tokens per operation class.

**Pros**: mature and battle tested against nation state adversaries; hides the use of Zéro from the ISP when bridges are used; embeds without a daemon, root, or user configuration; Arti is designed for exactly this and is audited as part of the Tor ecosystem; hideable in the binary.

**Cons**: latency 0.3 to 2 s per request; battery drain from circuit maintenance; Tor traffic is fingerprintable by a firewall; a global passive adversary can correlate timing; bandwidth too low for HD video.

### Option 2: Purpose built mixnet (Sphinx packets, per hop delays, cover traffic)

**Pros**: stronger resistance to timing correlation than Tor; cover traffic can hide activity patterns; no single point of trust.

**Cons**: research grade engineering, six or more months before a usable network; latency measured in seconds to minutes, incompatible with a feed; a novel network nobody has audited, which is the opposite of what a security product needs; cover traffic multiplies bandwidth cost.

### Option 3: Direct connections with a no logging policy

**Pros**: fast, simple, cheap.

**Cons**: fails the threat model outright. A court order within the log retention window, a compromised relay, or a network observer recovers the IP. "We delete logs after 24 hours" is a promise about a database, not a technical guarantee, and cannot be audited by a user.

## Decision

**Chosen option**: Option 1, embedded Tor via Arti, with per class circuit isolation, pluggable transports, mandatory padding, capability addressed blind blobs, and no direct fallback.

**Implementation component**: `zero/transport` (to be created), built on the `arti-client` crate.

## Rationale

Option 1 is the only choice where the security property already exists and has survived adversarial pressure for two decades. Option 2 could be stronger on paper but would ship a novel anonymity network that no auditor can vouch for, which inverts the project's stated reason for using audited crates: do not roll your own cryptography, and do not roll your own anonymity network either. Option 3 fails the arrest test, which is the only requirement that matters.

The no fallback rule is the non obvious part and it is deliberate. A product that silently leaks under pressure protects its users least when they are most at risk. Better to fail loudly, offline, with a clear message.

## Feature design

### Two layers, each with a narrow failure mode

```text
  app                publishes, reads, DMs, polls
   │
   ▼
 transport layer    Arti client, circuit isolation per class,
 (zero/transport)   pluggable transports, no fallback path
   │
   ▼   Tor circuit (3 hops)
   │
   ▼
 relay layer        opaque blobs, capability handles, TTL, no logs
 (zero/relay)       no account table, no address field, no request log
```

The transport layer cannot learn content. The relay layer cannot learn identity. Neither can produce the other half.

### Capability addressed storage

A relay stores `handle → blob` with a time to live. It has no user table.

- `handle = BLAKE3(domain || purpose || account_public_key || epoch)` for public data, so any reader who knows an author's public key can fetch that author's epoch bundle, and the relay can serve it without knowing who asked.
- **Inbox handles for DMs are different**: `handle = BLAKE3(domain || delivery_tag)` where `delivery_tag` is a rotating opaque tag published by the recipient inside their encrypted profile bundle to their correspondents. A relay cannot derive it from a public key, so it cannot enumerate DM recipients (**AC-10**).
- Nothing links two handles to the same user.

### Public accounts have public activity, and that is accepted

A relay necessarily learns that some account (identified by a public key hash) has traffic in an epoch. For a public broadcast network this is the same information a newspaper has: this author published today. What the relay must not learn, and does not: who read it, who follows it, or who authored any specific connection.

### Following is local, therefore invisible

Because posts are public and fetchable by handle, a reader needs no relationship with the author to read them. Following is a local list. This removes an entire class of leak:

- no follow request message,
- no follower count,
- no visible audience,
- no possibility of a relay enumerating an edge (**AC-3**, **AC-4**).

The product consequence is deliberate and must be reflected in the UI: **there is no follower counter.** Statistics move to opt-in later.

### Padding classes

| Class | Nominal payload | Used for |
|---|---|---|
| `S` | 4 KiB | text post, graph-free metadata, DM |
| `M` | 256 KiB | image post, DM with attachment |
| `L` | 8 MiB | short video (480p, 15 s) |

Blobs are padded to the class ceiling before submission; fetch requests are padded to a single fixed size. Wire size therefore reveals the class, never the exact size (**AC-5**).

### Circuit isolation

Arti isolation tokens, one per operation class: `publish`, `read`, `dm`, `discovery`, `bootstrap`. A relay therefore sees one class at a time from a client. Isolation is configured in the transport layer and is not bypassable by callers: the app cannot request a circuit for an arbitrary class.

### Pluggable transports and the blocked network path

Order of attempts at startup, each with a bounded timeout, and a single retry round:

1. vanilla Tor (directory consensus)
2. `obfs4` bridges (hardcoded seeds plus operator supplied)
3. `snowflake` (WebRTC)
4. `webtunnel` (HTTPS, CDN friendly)

If all fail: offline state, explicit message, and **no further network attempt of any kind** (**AC-1**, **AC-7**).

Relay list discovery: hardcoded bootstrap relays plus signed relay manifests gossiped between relays; a client verifies operator signatures and never trusts a single source.

### Rate limiting without addresses

Anonymity removes the usual knob. Accounting is by capability instead:

- **proof of work** per submission, difficulty scaled by relay load (a Hashcash style BLAKE3 leading-zeros puzzle, verified in constant time),
- **per handle quota** per epoch (for example 200 posts per author per day),
- **read amplification cap**: one blob per (author, epoch) per circuit, so a reader cannot use relays as a free CDN by hammering the same author.

### Latency budget and what the user sees

| Operation | p95 target | UX treatment |
|---|---|---|
| Publish post | 3 s | optimistic local insert, "sending" badge, retry with jitter |
| Feed fetch (20 posts) | 5 s | skeleton rows, no spinner freeze |
| DM send | 3 s | single check, then double check on confirm |
| Video first frame | 20 s | explicit tap to play, no autoplay |
| Startup bootstrap | 10 s | progress state, retry button on failure |

Bootstrap runs once per app session; circuits are kept warm while the app is foregrounded and rebuilt on return.

### What the relay is allowed to be

Single purpose binary: store blob, serve blob by handle, expire by TTL. Storage schema is `(handle, class, ttl, bytes)`. There is no request log, no address field, no account table, and the relay accepts connections only over the transport. Operators are encouraged to run relays in jurisdictions chosen for that purpose, and the client treats each relay as untrusted (**AC-2**, **AC-9**).

## Build plan

1. Create `zero/transport` crate wrapping `arti-client` with the five isolation classes and a `TransportError::Offline` path that has no direct fallback, satisfies **AC-1**, **AC-6**
2. Implement pluggable transport negotiation (vanilla, obfs4, snowflake, webtunnel) with bounded timeouts and the all-fail offline state, satisfies **AC-7**
3. Implement padding to the `S`/`M`/`L` classes with fixed fetch request sizing, satisfies **AC-5**
4. Implement handle derivation for public bundles (`account_public_key || epoch`) and rotating delivery tags for DM inboxes, satisfies **AC-9**, **AC-10**
5. Implement the proof of work submission token and per handle quotas, satisfies **AC-8**
6. Create `zero/relay` crate: blob store with schema `(handle, class, ttl, bytes)`, TTL expiry, no logging, transport-only listener, satisfies **AC-2**
7. Implement the local follow list and the absent network path, with a test asserting zero egress on follow, satisfies **AC-3**, **AC-4**
8. Implement video constraints (480p, 15 s, tap to play) in the client policy layer, satisfies **AC-11**
9. Benchmark latency budgets on a reference device and publish the numbers, satisfies **AC-12**
10. Write the threat model test suite: circuit isolation, padding sizes, no-fallback, PoW rejection, relay schema audit, satisfies **AC-1** through **AC-10**

## Consequences

**Positive**:
- The arrest test passes at the network layer: there is nothing to subpoena and no IP to recover.
- Following is invisible, which removes the highest value metadata a social network produces.
- No fallback means the security property cannot degrade silently.
- Relays are cheap, dumb, and replaceable, so censorship resistance scales with operator count.

**Negative / tradeoffs**:
- Latency is 5 to 20 times a direct connection. This is a real product handicap against mainstream apps.
- Battery usage increases measurably.
- Tor is blocked in some networks, and bridges may be blocked too, which makes the app unusable in exactly the most repressive places.
- Video quality is capped at 480p and 15 seconds. HD video is incompatible with this spec.
- No follower counts and no audience insights in v1.
- Proof of work costs the user a fraction of a second per post and is unfamiliar UX.

**Neutral**:
- Public accounts visibly have traffic per epoch, an accepted consequence of public broadcast.
- Relay operators become a community to bootstrap; a network with three relays is a network with three points of failure for availability, not for trust.

### Residual risks, stated plainly

1. **Global passive adversary.** An adversary who observes a large fraction of the internet can correlate timing and volume across Tor. Mitigated, not solved.
2. **Tor blocking.** A network that blocks Tor and all bridges makes the app unusable. There is no clean fix; the answer is more transports.
3. **Endpoint compromise.** If the phone is seized and unlocked, the local database and keys are exposed. Mitigated by encryption, the platform keystore, and an app level lock; not by this spec.
4. **Size class leakage.** Padding hides exact size, not class. An 8 MiB upload says "video".
5. **Relay operator misconduct.** An operator could log what passes, which in our design is opaque blobs plus handles. Useful for traffic analysis, not for identification, and the harm is bounded by that plus multiplicity of relays.
6. **iOS background limits.** Circuits die and notifications lag. This is an OS policy we cannot override.
7. **Self identification by content.** No transport fixes a post that names its author.

## Follow-up

- [ ] Username registry enumeration is the remaining link (a relay can list registered accounts). Address in the identity spec (0003).
- [ ] Consider a two relay independent path for DM submission to reduce single relay visibility.
- [ ] Measure real world battery cost on iOS and Android, publish the numbers.
- [ ] Evaluate `Nym` or a mixed strategy for the DM class only, where latency tolerance is higher than for the feed.
- [ ] Decide the offline UX copy so a blocked user understands the app is protecting them rather than broken.

## References

**Project sources**:
- `docs/scope/scope.md` — security promise, attribution channel table, feature 2
- `docs/specs/0001-cryptographic-foundations-protocols.md` — key hierarchy used for signing blobs

**Practices & standards**:
- Tor specifications (circuit, pluggable transports)
- Arti, the Rust Tor implementation
- Hashcash style proof of work for address-less rate limiting
- Padding and batching as traffic analysis countermeasures

**Links**:
- Arti: https://gitlab.torproject.org/tpo/core/arti
- Tor pluggable transports: https://spec.torproject.org/pt-spec
- obfs4: https://github.com/Yawning/obfs4
- Snowflake: https://snowflake.torproject.org/
- WebTunnel: https://blog.torproject.org/webtunnel-bridges/