# Multi-Agent MEP Company (Rust)

**12,000 specialist agents. One shared model. 54 divisions.**

A construction/engineering company of AI agent personas — civil, HVAC,
MEP, architecture, electrical, plumbing, fire & safety, science, weather,
environment, government rules, soil testing, inspection, approval
officers, a Chief Judge, Board, CEO — and the Owner, who only says the
project type, area and budget. Everything else (rooms, design, R&D, cost
control, drawings, approvals) is handled by the company.

Only the agents a task needs are activated; the rest stay standby, so
RAM and storage stay small. Every process reports **up** (lower to
higher) and **down** (higher to lower), passes an Approval Officer gate
and an Inspection gate, and gets a Chief Judge verdict before the
Owner's final decision. Even the Owner is politely corrected with
evidence when an instruction is wrong or unsafe.

## Run

```bash
cargo build --release
./target/release/multi-agent-mep company
./target/release/multi-agent-mep "school building venum 20000 sqft budget 3 crore"
./target/release/multi-agent-mep "hospital 50000 sqft budget 25 crore"
```

Tanglish and English briefs both parse (crore/lakh, sqft).

## Sample output (school, 20,000 sqft, Rs 3 crore)

Concept estimate Rs 5.80 crore, ~44 TR cooling, ~100 kW power.
Chief Judge: **REJECTED-REVISE** — shortfall Rs 2.80 crore, with
cost-control options (phase construction / reduce area / raise budget).
Safety is never cut. Rates are concept-stage assumptions, clearly
marked; final design must be verified by licensed engineers and local
codes (NBC, IS, ASHRAE, CMDA/DTCP, fire NOC).

## Architecture

- `data/agents.json` — 12,000 agents: id, name, division, role level,
  reports_to, expertise, triggers. Hierarchy: Workforce -> Foreman ->
  Specialist -> Team Lead -> Manager -> Director -> CEO -> Board ->
  Inspection -> Approval Officers -> Chief Judge -> Owner.
- `src/main.rs` — registry loader, keyword router, brief parser
  (Tanglish/English), room program, concept estimate, reporting chain.
- One model serves every agent persona; CAD drawing connects via
  CADCraft MCP (`cadcraft-cli mcp`) — see REFERENCES.md.

## Honest limits

Agent personas are not 12,000 separate models. Concept estimates are
thumb rules, not construction documents. A trained model + MCP tools +
human verification are required for real drawings and calculations.

## License

MIT OR Apache-2.0 (see LICENSE-MIT / LICENSE-APACHE).

## Testing

**89 automated tests** (79 unit + 10 CLI integration), run on every push
by GitHub Actions CI (build + test + sample runs on GitHub's servers —
third-party verification, green tick on the repo):

```bash
cargo test
```

Coverage: registry integrity (12,000 agents, 54 divisions, unique ids,
every reporting chain reaches the Owner, no cycles), Inspection /
Science / Weather / Environment / Government Rules / Soil / Demo /
Design / Approval teams present, Chief Judge + CEO + Board structure,
brief parsing (school/house/hospital/office/hotel/warehouse/college/
factory, crore/lakh, sqft/cent/ground/acre, Tanglish), estimate math,
Chief Judge verdicts (shortfall rejection with exact amount, missing
budget/area), Owner-correction safety guard, routing (specialists only,
workforce standby), up/down reporting chains, room programs, and
end-to-end CLI behaviour including error handling.
