# ArisanChain — Arisan Tanpa Bendahara

**Purpose.** In Indonesia, *arisan* is a rotating savings circle: every member
contributes the same amount each round, and one member takes the whole pot in
rotation. The weak point is the *bendahara* (treasurer) who holds everyone's
money until payout day. If that person disappears, the circle loses everything.

ArisanChain removes the treasurer. Contributions go into a Soroban contract on
Stellar. The moment the last member pays, the contract releases the full pot
to this round's recipient automatically — no one ever holds the group's money.
If a round stalls past its deadline, members who already paid can reclaim
their deposit, so funds are never stuck.

![ArisanChain live state from Soroban RPC](app/screenshot.png)

## How it works

1. `initialize(token, amount, members, round_secs)` — create a circle with a
   fixed contribution, members in payout rotation order, and a round deadline.
2. `deposit(member)` — pay this round's fixed amount (native XLM via the
   Stellar Asset Contract). The last deposit triggers automatic payout of
   `amount × members` to the round's recipient and opens the next round.
3. `claim_refund(member)` — after the deadline, a payer who is stuck in an
   incomplete round takes their deposit back.
4. `state()` / `has_paid(member)` — read-only circle status for the app.

## Live on Stellar testnet

- Contract ID: `CAYRIAZHVFV3YAJCTF3BQ5JLFEAR2J4INTLE3N2PURMRLTEKRAJ6SBLY`
- Deploy tx: `08a398f6ce5093b1b93317a79762ca94c72bcf2dfc16d6c5b9d02a8882649ac5`
- Initialize tx: `c396ada7ebc8b212b820bd4e476d43003ef446d7bd7aba2543999e9da294d725`
- Round 0 deposits (1 XLM × 3 members):
  - `3e3e7e99ca897e5ed5dbd75cb37186a36038feb41501c7a7443edb425bc2611e`
  - `67902447b50fb46c65e636ae00a2e4b42f8b6d1eaed20cc60b2b6cca1289ec06`
  - `e36cd9407835cddc3cbb358628d085c29ba39dc68aa8606163cc0c603047c497`
  - The third deposit released the 3 XLM pot to member A and advanced the
    circle to round 1 (next recipient: member B), verified via `state()`.
- Explorer: https://stellar.expert/explorer/testnet/contract/CAYRIAZHVFV3YAJCTF3BQ5JLFEAR2J4INTLE3N2PURMRLTEKRAJ6SBLY

## Run it (one command)

```bash
./scripts/demo.sh
```

Runs the contract tests, builds the WASM (`wasm32v1-none`), prints the live
contract, and serves the app at http://localhost:8080.

Requirements: Rust with the `wasm32v1-none` target, Python 3. To deploy your
own circle you also need the [Stellar CLI](https://developers.stellar.org/docs/tools/cli):

```bash
stellar contract deploy --wasm target/wasm32v1-none/release/arisanchain.wasm \
  --source <identity> --network testnet
stellar contract invoke --id <CONTRACT_ID> --source <identity> --network testnet -- \
  initialize --token CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC \
  --amount 10000000 --members '["G...","G...","G..."]' --round_secs 604800
```

## Tests

`cargo test --release` — 3 tests: full rotation payout + stalled-round refund,
double-deposit rejection, and non-member rejection.

## Honest boundaries

Testnet demo with test XLM only. A production version needs mainnet audit,
member identity/social recovery UX, and fiat on/off-ramp integration so
non-crypto arisan groups can join with rupiah.
