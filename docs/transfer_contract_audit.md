# Transfer & Contract System Audit

An end-to-end audit of transfers, contracts, clauses, bonuses, loans, registration, financial fair play, and UI/backend parity across `fsw-core`, `src-tauri`, and `src/`.

---

## 1. Clause, Bonus & Rule Enforcement Matrix

| Feature / Rule | Defined / UI / Negotiated | Actually Enforced in Engine? | Notes & Location |
| --- | --- | --- | --- |
| **Base weekly wage** | Yes | **Yes** | Paid weekly via [`all_weekly_wages`](../crates/fsw-core/src/career/market.rs#L674-L709) in [`weekly_finances`](../crates/fsw-core/src/career/mod.rs#L1776-L1809). |
| **Signing-on bonus & Agent fee** | Yes | **Partial** | Paid on transfer & full-dialog renewal; legacy [`offer_renewal`](../crates/fsw-core/src/career/market.rs#L1569-L1624) skips agent fees; neither renewal path checks affordability. |
| **Match bonuses** (`appearance`, `goal`, `assist`, `clean_sheet`) | Yes | **Partial (User only)** | Paid in [`career/mod.rs`](../crates/fsw-core/src/career/mod.rs#L1429-L1479) via [`match_bonus`](../crates/fsw-core/src/model/records.rs#L227-L235), **only for `career.club_id`** (not AI clubs). Legacy [`offer_renewal`](../crates/fsw-core/src/career/market.rs#L1604-L1610) silently drops them. |
| **Image rights (`image_rights_pct`)** | Yes | **Partial (User only)** | Paid monthly in [`contracts::monthly`](../crates/fsw-core/src/career/extra/contracts.rs#L77-L99) only for `career.club_id`. |
| **Yearly wage rise (`yearly_rise_pct`)** | Yes (valued in negotiation) | **No (Dead)** | Never applied to `wage_weekly` at season end or contract anniversary. |
| **Loyalty bonus (`loyalty_bonus`)** | Yes (valued in negotiation) | **No (Dead)** | Never paid out during or at end of contract. |
| **Release clauses** (`release_clause`, `release_foreign`, `release_higher_division`) | Yes | **Partial (AI sellers only)** | Enforced in [`release_fee_for`](../crates/fsw-core/src/career/market.rs#L796-L803) for single-installment bids against AI clubs only. **Not enforced** on bids for the user's players, and AI buyers never check clauses when bidding. |
| **Conditional release clauses** (`release_on_relegation`, `release_non_promotion`) | Model & Deals UI | **Partial (Buggy)** | Triggered in [`chronicle::wage_clauses`](../crates/fsw-core/src/career/chronicle.rs#L336-L377), but permanently overwrites `release_clause`, checks borrowing club for loaned players, and `NegotiationDialog` omits both. |
| **Continental release clause (`release_international`)** | Model & Deals UI | **No (Dead)** | Displayed in [`deals.rs`](../crates/fsw-core/src/career/extra/deals.rs#L616), never checked in [`release_fee_for`](../crates/fsw-core/src/career/market.rs#L796-L803). |
| **Promotion rise / Relegation cut** (`promotion_rise_pct`, `relegation_cut_pct`) | Yes | **Partial (Buggy)** | Applied in [`chronicle::wage_clauses`](../crates/fsw-core/src/career/chronicle.rs#L346-L357), but uses `p.club_id` (wrong club for loaned-out players) and `promotion_rise_pct` is valued even in Tier 1. |
| **Club & Player extension options** (`club_option_years`, `player_option_years`) | Yes (+ Deal Room buy-in) | **No (Dead)** | No exercise action exists; never checked before expiry in [`season_end.rs`](../crates/fsw-core/src/career/season_end.rs#L229-L281). |
| **Promised Squad Role (`ContractTerms.status`)** | Yes (valued in negotiation) | **No (Dead)** | [`dynamics::factors`](../crates/fsw-core/src/career/dynamics.rs#L502) ignores `c.terms.status` and computes role purely from squad ability rank. |
| **Sell-on clause (`sell_on_pct`)** | Yes | **Partial** | Paid in [`market::complete`](../crates/fsw-core/src/career/market.rs#L1046-L1057) for permanent deals; skipped by [`exercise_option`](../crates/fsw-core/src/career/market.rs#L1698-L1743). |
| **Buy-back clause (`Offer.buy_back_fee` / `Market.buy_back`)** | Yes (OfferForm UI) | **No (Dead)** | Written in [`complete`](../crates/fsw-core/src/career/market.rs#L1058-L1062), never read anywhere. Separate from [`duties::squad::buy_back`](../crates/fsw-core/src/career/duties/squad.rs#L503-L515) (delegated sales only). |
| **Installments (1–3 seasons)** | Yes | **Partial (Budget bug)** | Settled on 1 July via [`pay_installments`](../crates/fsw-core/src/career/market.rs#L1960-L1968), but [`can_afford`](../crates/fsw-core/src/career/market.rs#L756) only checks 1st installment while [`complete`](../crates/fsw-core/src/career/market.rs#L1064) deducts full fee. |
| **Bosman Pre-Contracts & U24 Compensation** | Yes | **Partial (Bugs)** | Includes England 1-month domestic vs 6-month foreign rule in [`pre_contract_allowed_for`](../crates/fsw-core/src/career/market.rs#L274-L287); missing budget/embargo check on U24 comp and missing renewal blocker. |
| **Loan Option to Buy (`option_to_buy`)** | Yes | **Broken in UI** | Backend [`exercise_option`](../crates/fsw-core/src/career/market.rs#L1698-L1743) exists, but UI button in [`market.tsx`](../src/screens/career/market.tsx#L532-L618) is unreachable because `p.own` is `false` for loaned-in players! |
| **Loan Obligation to Buy (`mandatory_buy`)** | Yes (OfferForm UI) | **No (Dead)** | Stored on [`Loan.clauses`](../crates/fsw-core/src/career/market.rs#L1121), never executed when the loan ends. |
| **Loan Recall (`recall_from`)** | Yes | **Partial (Broken on market loans)** | [`loans::started`](../crates/fsw-core/src/career/extra/loans.rs#L146-L152) is only called for affiliate loans in [`clubhouse.rs`](../crates/fsw-core/src/career/extra/clubhouse.rs#L387), never in [`market::complete`](../crates/fsw-core/src/career/market.rs#L1114-L1124). |
| **Loan Playing-Time Promise & Unused Fee** | Model only | **No (Dead)** | Defined in [`LoanClauses`](../crates/fsw-core/src/model/depth.rs#L313-L326), never read or written. |
| **Squad Registration & Work Permits** | Yes | **Partial (User only + bug)** | Enforced on user's club; injury replacement outside window is impossible at the 25-man cap; permits unchecked for AI clubs; appeals leak globally across clubs. |
| **Financial Fair Play (FFP)** | Yes | **Partial (User only + bypass)** | Enforced on user's club only; embargo easily bypassed via `revise_offer`, `accept_counter`, `exercise_option`, or PreContract U24 fees. |
| **Competition `RegistrationRules`** (`loan_limit`, `loan_limit_same_league`, `windows`, `max_squad_number`, `salary_cap`, `registration_embargo_below`) | Model only | **No (Dead)** | Defined in [`RegistrationRules`](../crates/fsw-core/src/model/depth.rs#L803-L828), completely ignored by `market.rs` and `registration.rs`. |

---

## 2. Critical Bugs & Broken Flows

### 2.1 Loan Option-to-Buy Button Is Unreachable in UI
- [`market::prospect`](../crates/fsw-core/src/career/market.rs#L2779) computes:
  ```rust
  let own = p.club_id == Some(career.club_id) && p.loan.is_none();
  ```
- [`ProspectDialog`](../src/screens/career/market.tsx#L532-L536) only renders [`OwnPlayer`](../src/screens/career/market.tsx#L605-L618) (which holds the `"Take up the option"` button calling `api.exerciseOption`) when `p.own` is `true`.
- Because `p.own` is always `false` whenever `p.loan.is_some()`, **no user can ever click "Take up the option"** in the UI.
- Even on the backend, [`exercise_option`](../crates/fsw-core/src/career/market.rs#L1698-L1743) bypasses: transfer embargo, wage budget check, transfer window check, sell-on payout/cleanup, seller `transfer_budget` credit, personal terms negotiation, signing bonus/agent fee, and market inflation tracking.

### 2.2 Emergency Injury Registration Replacement Is Deadlocked
- [`registration::set`](../crates/fsw-core/src/career/extra/registration.rs#L148-L163) intends to allow registering a replacement outside a transfer window when a registered player is injured for 60+ days (`long_injury`).
- However, lines 154–156 unconditionally block unregistering *anyone* outside a window:
  ```rust
  if !open(career) && !registered {
      return Err("Players can only be taken off the list while registration is open.".into());
  }
  ```
- If the squad is already at the 25-man limit, the user cannot remove the injured player first, so registering the replacement immediately fails [`problem`](../crates/fsw-core/src/career/extra/registration.rs#L107-L126) with *"There is no room"*.

### 2.3 Renewal Allowed After Bosman Pre-Contract Is Already Signed
- [`market::has_pre_contract`](../crates/fsw-core/src/career/market.rs#L2064-L2066) is checked only by delegated staff renewals ([`duties/mod.rs`](../crates/fsw-core/src/career/duties/mod.rs#L1570)) and display views.
- It is **not** checked in [`renewal_blocker`](../crates/fsw-core/src/career/market.rs#L1628-L1643), [`offer_renewal`](../crates/fsw-core/src/career/market.rs#L1569-L1624), [`sign_renewal`](../crates/fsw-core/src/career/market.rs#L1647-L1679), or [`negotiate::open`](../crates/fsw-core/src/talk/negotiate.rs#L597-L629).
- A user can renew a player who already agreed a pre-contract, pay signing bonus + agent fee, and on 1 July [`rollover_start`](../crates/fsw-core/src/career/market.rs#L1984-L1996) wipes the new contract and transfers him anyway.
- Relatedly, [`rollover_start`](../crates/fsw-core/src/career/market.rs#L1988-L1995) wipes `p.club_id = None; p.contract = None;` *before* calling `complete(world, career, id)`. If `complete()` then collapses (e.g., buyer hit `MAX_SENIORS`), the player is stranded as a free agent.

### 2.4 Season-End Wage & Release Clauses Apply to the Wrong Club for Loaned Players
- In [`season_end::rollover`](../crates/fsw-core/src/career/season_end.rs#L159-L186), [`chronicle::season_end`](../crates/fsw-core/src/career/chronicle.rs#L261-L267) calls [`wage_clauses`](../crates/fsw-core/src/career/chronicle.rs#L336-L377) **before** [`market::rollover_start`](../crates/fsw-core/src/career/market.rs#L1973-L1983) returns loaned players.
- `wage_clauses` reads `p.club_id` (the borrowing club!) instead of `p.loan.parent_id.unwrap_or(p.club_id)`. If a borrower is promoted or relegated, the **parent club's** contract gets a permanent wage change or relegation release clause!
- Also, `release_on_relegation` / `release_non_promotion` permanently overwrites `c.release_clause`, never reverting if the club is later promoted.

### 2.5 Legacy Renewal Silently Discards Bonuses, Clauses & Role
- [`TermsForm`](../src/screens/career/market.tsx#L139-L218) lets the user edit `relegation_release`, `appearance_bonus`, `goal_bonus`, and `role` on renewals, and submits them to [`market::offer_renewal`](../crates/fsw-core/src/career/market.rs#L1569-L1624).
- [`judge_terms`](../crates/fsw-core/src/career/market.rs#L611-L635) ignores `appearance_bonus`, `goal_bonus`, and `relegation_release`, and on acceptance line 1609 writes `terms: Default::default()`, silently throwing away all of them (and wiping any existing clauses like `image_rights_pct` or `promotion_rise_pct`).

### 2.6 Market Loans Never Receive Recall Dates
- [`extra::loans::started`](../crates/fsw-core/src/career/extra/loans.rs#L146-L152) is documented as *"Every new loan gets a recall date. Called when a loan starts."*
- It is only called in [`clubhouse::send`](../crates/fsw-core/src/career/extra/clubhouse.rs#L387) (affiliate loans) — **never** in [`market::complete`](../crates/fsw-core/src/career/market.rs#L1114-L1124). Regular loans out always display `"No clause"` and can never be recalled unless the player plays under 1/3 of matches.

### 2.7 Impossible to Pay a Fee for an Expiring Player in January
- [`kind_for`](../crates/fsw-core/src/career/market.rs#L898-L908) checks `pre_contract_allowed_for` *before* `DealKind::Permanent`.
- From 1 Jan to 31 Jan, any non-English-domestic player whose contract ends on 30 June can **only** be approached as a July 1 `PreContract` — you cannot pay a transfer fee to sign them immediately in the winter window.

### 2.8 Validation & Data Integrity Mismatches
- **UI vs Backend caps in [`NegotiationDialog.tsx`](../src/comms/NegotiationDialog.tsx#L328-L343)**:
  - `club_option_years` / `player_option_years` allow `max={3}` in UI, but [`Package::check`](../crates/fsw-core/src/talk/negotiate.rs#L163) errors above `2`.
  - `image_rights_pct` allows `max={100}` in UI, but [`Package::check`](../crates/fsw-core/src/talk/negotiate.rs#L157) errors above `60`.
- **Phantom contracts from shirt numbers**: [`registration::set_number`](../crates/fsw-core/src/career/extra/registration.rs#L449-L456) and [`auto_numbers`](../crates/fsw-core/src/career/extra/registration.rs#L513-L520) fabricate a `£0/wk` contract expiring `today + 365 days` (not 30 June, breaking Bosman detection) if a player has `contract: None`.
- **Work permit appeals leak globally**: [`registration.appeals`](../crates/fsw-core/src/career/extra/registration.rs#L229-L231) is keyed only by `player_id`, not `(club_id, player_id)` (though cleared on club switch in `reset_club`, it still affects any other club queried via `permit()`).
- **Two disconnected buy-back systems**: [`duties::squad::buy_back`](../crates/fsw-core/src/career/duties/squad.rs#L503-L515) forces a deal via `make_offer` + overwriting `d.counter` + `accept_counter` (which double-calls `open_terms` if the offer already accepted, or revives a collapsed deal if the seller had ≤2 GKs), while `Offer.buy_back_fee` / `Market.buy_back` does nothing at all and is never pruned in `rollover_start`.

---

## 3. Major Exploits & Rule Bypasses

### 3.1 Contract Negotiation "Free Discount" Exploits ([`talk/negotiate.rs`](../crates/fsw-core/src/talk/negotiate.rs#L468-L518))
Because [`negotiate::value`](../crates/fsw-core/src/talk/negotiate.rs#L468-L486) and [`wanted`](../crates/fsw-core/src/talk/negotiate.rs#L498-L518) price clauses that are **never executed** or **never enforced**, a player can legally sign stars for near-zero wages:
1. **Infinite Loyalty Bonus**: Set `loyalty_bonus = £50,000,000` → adds `£50m × 0.6 / (52 × years)` to weekly perceived value, drops required `wage_weekly` to `£0/wk`, is never checked against budget/balance, and **never pays out**.
2. **25% Yearly Wage Rise**: Set `yearly_rise_pct = 25` on a 5-year deal → multiplies perceived value of base wage by `1.50×`, yet **never increases the wage**.
3. **100% Promotion Rise in Tier 1**: `promotion_rise_pct = 100` adds `+12%` perceived value even when the club is already in Tier 1 and **cannot be promoted**.
4. **+2 Player Option Years**: Adds `+3%` perceived value and **never triggers**.
5. **Promise `Role::Star` to Everyone**: Reduces `wanted` by up to `12%` (vs `Prospect`) and inflates bonus valuation up to `6×`, with **zero playing-time happiness penalty** because [`dynamics::factors`](../crates/fsw-core/src/career/dynamics.rs#L502) ignores `c.terms.status`.

### 3.2 Financial Fair Play Embargo Bypass
- [`fairplay::signing_check`](../crates/fsw-core/src/career/extra/fairplay.rs#L107-L114) is **only** called in [`make_offer`](../crates/fsw-core/src/career/market.rs#L1310).
- Under a transfer embargo, a user can:
  - Bid `£0` in `make_offer` (passes `fee > 0` check), then call [`revise_offer`](../crates/fsw-core/src/career/market.rs#L1388) or [`accept_counter`](../crates/fsw-core/src/career/market.rs#L1401) for any fee.
  - Sign a U24 player via `PreContract` (pays up to ~£2m compensation with no embargo or budget check).
  - Loan with `£0` fee and trigger `exercise_option`.

### 3.3 3-Installment Transfer Budget Overdraft
- [`can_afford`](../crates/fsw-core/src/career/market.rs#L756-L760) checks only `offer.fee / installments` against `transfer_budget`, while [`complete`](../crates/fsw-core/src/career/market.rs#L1064) deducts the full `d.offer.fee`.
- With a £10m budget, you can bid £30m over 3 installments and drive `transfer_budget` to `-£20m`.
- Conversely, renewals ([`offer_renewal`](../crates/fsw-core/src/career/market.rs#L1601), [`sign_renewal`](../crates/fsw-core/src/career/market.rs#L1661), [`negotiate::sign`](../crates/fsw-core/src/talk/negotiate.rs#L822)) and [`release`](../crates/fsw-core/src/career/market.rs#L1537) never check balance or transfer budget at all for signing bonuses, agent fees, or termination payoffs.

### 3.4 Release Clauses Are One-Sided (Ignored on User's Players)
- Any AI bid for the user's player goes to `Stage::AwaitingUser` ([`market.rs`](../crates/fsw-core/src/career/market.rs#L2353-L2371)), and [`answer_bid`](../crates/fsw-core/src/career/market.rs#L1483-L1486) allows rejecting it even if the bid meets or exceeds a release clause.
- Meanwhile, AI buyers never inspect `release_fee_for` in [`ai_plan`](../crates/fsw-core/src/career/market.rs#L2155) or [`ai_offer`](../crates/fsw-core/src/career/market.rs#L2336), so bargain release clauses on user players are never exploited by AI clubs.

### 3.5 Deadline Day Desk Spam & Same-Seed RNG Loop
- [`TransfersPanel.tsx`](../src/screens/career/TransfersPanel.tsx#L67-L76) allows opening the Deadline Day Desk on **any open window day**, not just 31 Aug / 31 Jan, and [`deadline_day_step`](../crates/fsw-core/src/career/market.rs#L2862-L2896) does not guard with `is_deadline_day(today)` or persist `hour` in `Career`.
- Each hourly click re-runs [`market::daily`](../crates/fsw-core/src/career/market.rs#L1797) using [`career.rng`](../crates/fsw-core/src/career/mod.rs#L540-L542) seeded **solely by `career.date`**, replaying identical RNG decisions up to 14× per open/close cycle and duplicating date-gated inbox messages (e.g., Jan 1 Bosman / Jan 2 expiring alerts / scout report alerts).

### 3.6 Out-of-Window Affiliate Loans & Recalls
- [`clubhouse::send`](../crates/fsw-core/src/career/extra/clubhouse.rs#L368-L392) has no window check and no `MAX_SENIORS` check on the affiliate club, allowing mid-season loans at any time of year.
- [`loans::recall`](../crates/fsw-core/src/career/extra/loans.rs#L46-L70) also has no window check or `MAX_SENIORS` check.

---

## 4. Architectural & Realism Gaps

1. **Two Parallel Contract Negotiation Pipelines**:
   - Legacy [`market::offer_terms`](../crates/fsw-core/src/career/market.rs#L1417) / [`offer_renewal`](../crates/fsw-core/src/career/market.rs#L1569) (used by Transfers/ProspectDialog) vs. full [`talk::negotiate`](../crates/fsw-core/src/talk/negotiate.rs) (used by Contracts page & ChatDialog).
   - Different round limits (3 vs 5), different bonus/clause sets (`relegation_release` exists only in legacy; `assist_bonus`, `clean_sheet_bonus`, `image_rights_pct`, options exist only in `negotiate`), different agent-fee handling, and `NegotiationDialog` isn't even linked from the main `DealCard` transfer flow except indirectly via *"Call his agent"*.
2. **Heavy User-vs-AI Economic & Regulatory Asymmetry**:
   - **Match bonuses**, **image rights**, **FFP sanctions**, **work permits**, and **squad registration** (25-man / 8 homegrown / foreign limit) apply **only to the user's club**, not AI clubs.
   - AI clubs can sign unlimited non-permit foreign players, never pay match bonuses or image rights, never suffer FFP embargoes or points deductions, and ignore competition registration rules.
3. **Missing Core Football Transfer/Contract Rules**:
   - **Loaned players can play against their parent club** (`sheets.rs` never checks `loan.parent_id == opponent`).
   - **No loan limits** (`RegistrationRules.loan_limit` and `loan_limit_same_league` are unused).
   - **Single global transfer window** (1 Jul–31 Aug & 1 Jan–31 Jan hardcoded in [`window_closes`](../crates/fsw-core/src/career/market.rs#L250-L256); `RegistrationRules.windows` is unused, affecting summer leagues like Norway/Sweden).
   - **Sell-on cash-flow mismatch**: On a 3-installment sale, the seller pays 100% of any prior sell-on clause immediately on day 1 (potentially making `ledger.transfers_in` negative), while their `transfer_budget` is credited with `fee / 2` ignoring the sell-on deduction.
   - **No club-side counter clauses on outgoing sales**: On `DealCard` (`AwaitingUser`), the user can only counter with a flat fee — cannot request sell-on %, buy-back, or installments manually (sell-on & buy-back only attach if delegated staff accept via [`duties::squad::clauses`](../crates/fsw-core/src/career/duties/squad.rs#L461-L499)).
   - **No player-exchange / swap deals**, **no performance-based transfer add-ons** (e.g., fee after X appearances / international caps / promotion), **no cup-tied rules**, and **no loan termination by borrower**.
   - **Hardcoded `£0` transfer/wage sanity on `add_option`**: [`deals::add_option`](../crates/fsw-core/src/career/extra/deals.rs#L305-L329) charges a flat 5% wage increase for a 1-year club option that currently does nothing.

---

## 5. Prioritized Fix Roadmap

### P0 — Plug Exploits & Broken Core Flows
1. **Fix [`ProspectDialog`](../src/screens/career/market.tsx#L532) / [`prospect`](../crates/fsw-core/src/career/market.rs#L2779)** so loaned-in players can exercise `option_to_buy`, and harden [`exercise_option`](../crates/fsw-core/src/career/market.rs#L1698) (embargo, wage room, sell-on, seller budget, contract terms).
2. **Enforce `fairplay::signing_check`** in `revise_offer`, `accept_counter`, `exercise_option`, and `PreContract` U24 compensation; include U24 compensation in `can_afford`.
3. **Block renewals when `has_pre_contract(career, player_id)` is true** across `renewal_blocker`, `offer_renewal`, `sign_renewal`, and `negotiate::open`; in `rollover_start`, check `MAX_SENIORS` before wiping the old contract.
4. **Fix [`registration::set`](../crates/fsw-core/src/career/extra/registration.rs#L148-L163)** so a player injured 60+ days can be unregistered outside a window to free a slot for a replacement.
5. **Fix [`chronicle::wage_clauses`](../crates/fsw-core/src/career/chronicle.rs#L336-L377)** to resolve `parent_id` for loaned players (or run after loans return).
6. **Guard [`deadline_day_step`](../crates/fsw-core/src/career/market.rs#L2862)** by `is_deadline_day`, track `hour` in `Career` state, and include `hour` in the RNG fork so hourly ticks don't replay identical RNG or spam date-gated inbox messages.
7. **Fix UI max caps** in [`NegotiationDialog.tsx`](../src/comms/NegotiationDialog.tsx#L328-L343) (`options <= 2`, `image_rights_pct <= 60`) and make `can_afford` consistent with `complete` for multi-installment fees.

### P1 — Wire the Dead Clauses & Stop Valuation Exploits
1. **Wire `yearly_rise_pct`** (apply on 1 July in `season_end` for contracts continuing into the next season).
2. **Wire `loyalty_bonus`** (pay pro-rata annually or on contract completion/non-requested sale, and check affordability / cap in `negotiate::value`).
3. **Wire `club_option_years` & `player_option_years`** (add an `"Exercise club option"` command on Contracts/Deal Room before 30 June; auto-evaluate `player_option_years` in `season_end` before expiry based on happiness/age/wage).
4. **Wire `ContractTerms.status`** into [`dynamics::factors`](../crates/fsw-core/src/career/dynamics.rs#L502) (`c.terms.status.unwrap_or_else(|| market::role_at(...))`) so over-promising `Role::Star` actually causes unrest.
5. **Gate `promotion_rise_pct` / `relegation_cut_pct` valuation** in [`negotiate::value`](../crates/fsw-core/src/talk/negotiate.rs#L483) by whether the club can actually be promoted (`tier > 1`) or relegated.
6. **Wire `mandatory_buy`** at loan expiry in `market::daily` and `rollover_start` (auto-converting to permanent transfer + fee/sell-on settlement), and call `extra::loans::started` in `market::complete`.
7. **Unify `buy_back`** (`Market.buy_back` + `duties.buy_backs` + `seller_reply` auto-accept when the holder bids `>= buy_back_fee`) and **enforce release clauses on AI bids for user players** (auto-move to `PersonalTerms` instead of `AwaitingUser` when met in 1 installment; include `release_international` in `release_fee_for`).

### P2 — Unify Negotiations & Deepen Realism
1. **Retire legacy `offer_renewal` / `offer_terms`**, routing all renewals and transfer personal terms through `talk::negotiate` (adding `release_on_relegation` to `Package` and keeping `TermsForm` as a compact view or opening `NegotiationDialog`).
2. **Enforce `RegistrationRules`** from `model/depth.rs`: `loan_limit`, `loan_limit_same_league`, per-competition `windows`, `max_squad_number`, `salary_cap`, and `registration_embargo_below`.
3. **Close User-vs-AI gaps**: apply `permit_check` to AI transfers, pay match bonuses / image rights for AI clubs (or explicitly document scope), prevent loaned players from playing against `parent_id`, and allow paying a transfer fee in January for players entering their final 6 months.
