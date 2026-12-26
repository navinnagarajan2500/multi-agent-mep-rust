//! Multi-Agent MEP Company — Rust CLI.
//!
//! 12,000 specialist agent personas share ONE model. Only the agents a
//! task needs are activated, so RAM/storage stay small. Every process
//! reports up (lower -> higher) and down (higher -> lower), passes an
//! Approval Officer gate, an Inspection gate, and a Chief Judge verdict
//! before the Owner's final decision. Even the Owner is politely
//! corrected with evidence when an instruction is wrong/unsafe.

use serde::Deserialize;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::env;
use std::fs;
use std::process::ExitCode;

#[derive(Debug, Deserialize, Clone)]
struct Registry {
    count: usize,
    divisions: Vec<String>,
    agents: Vec<Agent>,
}

#[derive(Debug, Deserialize, Clone)]
struct Agent {
    id: String,
    name: String,
    division: String,
    #[serde(default)]
    role_level: Option<String>,
    #[serde(default)]
    reports_to: Option<String>,
    #[serde(default)]
    expertise: Option<String>,
    #[serde(default)]
    triggers: Vec<String>,
}

fn load_registry(path: &str) -> Result<Registry, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"))?;
    serde_json::from_str(&text).map_err(|e| format!("invalid agents.json: {e}"))
}

/// Keyword-score routing: pick the specialists whose triggers/expertise
/// match the brief. Workforce stays standby unless explicitly needed.
fn route<'a>(reg: &'a Registry, brief: &str, top_k: usize) -> Vec<(&'a Agent, i32)> {
    let brief_l = brief.to_lowercase();
    let words: HashSet<&str> = brief_l.split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() > 2).collect();
    let mut scored: Vec<(&Agent, i32)> = reg
        .agents
        .iter()
        .filter(|a| a.role_level.as_deref() != Some("Workforce"))
        .map(|a| {
            let mut score = 0i32;
            for t in &a.triggers {
                if brief_l.contains(&t.to_lowercase()) {
                    score += 10;
                }
            }
            if let Some(exp) = &a.expertise {
                for w in exp.to_lowercase().split(|c: char| !c.is_alphanumeric()) {
                    if words.contains(w) {
                        score += 1;
                    }
                }
            }
            (a, score)
        })
        .filter(|(_, s)| *s > 0)
        .collect();
    scored.sort_by(|a, b| b.1.cmp(&a.1));
    scored.truncate(top_k);
    scored
}

/// Escalation chain from an agent up to the Owner (reports_to links).
fn chain_up<'a>(reg: &'a Registry, start: &'a Agent) -> Vec<&'a Agent> {
    let by_id: HashMap<&str, &Agent> = reg.agents.iter().map(|a| (a.id.as_str(), a)).collect();
    let mut chain = vec![start];
    let mut seen = HashSet::from([start.id.as_str()]);
    let mut cur = start;
    while let Some(parent) = &cur.reports_to {
        match by_id.get(parent.as_str()) {
            Some(p) if seen.insert(p.id.as_str()) => {
                chain.push(p);
                cur = p;
            }
            _ => break,
        }
    }
    chain
}

#[derive(Debug, Default)]
struct Brief {
    project_type: String,
    area_sqft: f64,
    budget_inr: f64,
}

/// Parse Tanglish/English briefs: "school building venum 20000 sqft budget 3 crore"
fn parse_brief(text: &str) -> Brief {
    let t = text.to_lowercase();
    let project_type = ["warehouse", "hospital", "school", "college", "factory", "office", "hotel", "house"]
        .iter()
        .find(|k| t.contains(**k))
        .unwrap_or(&"building")
        .to_string();
    let nums: Vec<f64> = t
        .split(|c: char| !(c.is_ascii_digit() || c == '.'))
        .filter_map(|s| s.parse::<f64>().ok())
        .collect();
    let mut brief = Brief { project_type, ..Default::default() };
    // area in cent/ground/acre (Tamil Nadu land units) takes priority
    for (word, sqft_per) in [("cent", 435.6), ("ground", 2400.0), ("acre", 43560.0)] {
        if let Some(pos) = t.find(word) {
            if let Some(n) = t[..pos]
                .split(|c: char| !(c.is_ascii_digit() || c == '.'))
                .filter_map(|s| s.parse::<f64>().ok())
                .last()
            {
                brief.area_sqft = n * sqft_per;
            }
            break;
        }
    }
    // area: number before sqft/area, else largest plain number
    if brief.area_sqft == 0.0 {
        if let Some(pos) = t.find("sqft").or_else(|| t.find("sq ft")) {
        brief.area_sqft = t[..pos]
            .split(|c: char| !(c.is_ascii_digit() || c == '.'))
            .filter_map(|s| s.parse::<f64>().ok())
            .last()
            .unwrap_or(0.0);
        }
    }
    // budget: crore / lakh multipliers
    for (word, mult) in [("crore", 1e7), ("lakh", 1e5), ("lakhs", 1e5)] {
        if let Some(pos) = t.find(word) {
            if let Some(n) = t[..pos]
                .split(|c: char| !(c.is_ascii_digit() || c == '.'))
                .filter_map(|s| s.parse::<f64>().ok())
                .last()
            {
                brief.budget_inr = n * mult;
            }
        }
    }
    if brief.area_sqft == 0.0 {
        // plain-number area fallback, but never steal the budget figure
        let budget_num = if brief.budget_inr >= 1e7 {
            brief.budget_inr / 1e7
        } else if brief.budget_inr > 0.0 {
            brief.budget_inr / 1e5
        } else {
            -1.0
        };
        brief.area_sqft = nums
            .iter()
            .cloned()
            .filter(|n| *n != budget_num && *n >= 100.0)
            .fold(0.0, f64::max);
    }
    brief
}

/// Rough planning estimate. Rates are ASSUMPTIONS for concept stage only;
/// final design must be checked by licensed engineers + local codes.
fn estimate(brief: &Brief) -> (f64, f64, f64) {
    let rate_per_sqft = match brief.project_type.as_str() {
        "hospital" => 4200.0,
        "school" | "college" => 2900.0,
        "hotel" => 4500.0,
        "office" => 3200.0,
        "warehouse" | "factory" => 1800.0,
        _ => 2400.0, // house / building
    };
    let total = brief.area_sqft * rate_per_sqft;
    let cooling_tr = brief.area_sqft / 450.0; // rough thumb rule, verify by heat-load calc
    let power_kw = brief.area_sqft * 0.005;
    (total, cooling_tr, power_kw)
}

fn room_program(project_type: &str, area: f64) -> Vec<String> {
    match project_type {
        "school" | "college" => vec![
            format!("Classrooms: ~{} nos", (area / 1300.0).max(4.0) as u32),
            "Science labs, computer lab, library".into(),
            "Auditorium / multipurpose hall, canteen".into(),
            "Toilets (boys/girls/staff), admin, staff room".into(),
            "Playground, parking, fire egress stairs".into(),
        ],
        "hospital" => vec![
            "OPD, emergency, ICU, operation theatres".into(),
            "Wards, pharmacy, lab, radiology".into(),
            "CSSD, laundry, kitchen, mortuary".into(),
            "Medical gas, HVAC with HEPA for OT/ICU".into(),
        ],
        "house" => vec![
            "Living, kitchen, dining, pooja".into(),
            "Bedrooms with attached baths".into(),
            "Stairs, parking, sit-out".into(),
        ],
        _ => vec![format!("{project_type} spaces per brief, services, parking, fire egress")],
    }
}


#[derive(Debug, PartialEq)]
enum JudgeVerdict {
    ApprovedConcept,
    RejectedRevise { shortfall_inr: f64 },
    MissingBudget,
    MissingArea,
}

/// Chief Judge verdict: never blindly approves; missing data is asked
/// for, shortfall is rejected with the exact amount.
fn judge_verdict(brief: &Brief) -> JudgeVerdict {
    if brief.area_sqft <= 0.0 {
        return JudgeVerdict::MissingArea;
    }
    if brief.budget_inr <= 0.0 {
        return JudgeVerdict::MissingBudget;
    }
    let (total, _, _) = estimate(brief);
    if total > brief.budget_inr {
        JudgeVerdict::RejectedRevise { shortfall_inr: total - brief.budget_inr }
    } else {
        JudgeVerdict::ApprovedConcept
    }
}

/// Owner-correction guard: unsafe/wrong instructions are flagged with
/// evidence even when the Owner says them. Returns the correction.
fn safety_check(text: &str) -> Option<String> {
    let t = text.to_lowercase();
    let rules: &[(&[&str], &str)] = &[
        (&["no fire exit", "fire exit vendaam", "remove fire exit"],
         "Fire exit is mandatory (NBC Part 4); removing it will fail Fire NOC and endangers life."),
        (&["skip inspection", "inspection vendaam", "no inspection"],
         "Inspection gate cannot be skipped; every stage needs inspection + approval sign-off."),
        (&["6 inch beam", "6-inch beam", "150mm beam", "150 mm beam"],
         "A 6-inch (150mm) beam is unsafe for typical spans; depth must follow span/depth checks (IS 456) and structural design."),
        (&["no setback", "setback vendaam", "zero setback"],
         "Setback is required by local body rules (CMDA/DTCP); zero setback will be rejected for approval."),
        (&["cheap cement", "low quality", "quality vendaam"],
         "Material quality cannot be cut to save cost; safety is never cut, use cost-control options instead."),
    ];
    for (phrases, msg) in rules {
        if phrases.iter().any(|p| t.contains(p)) {
            return Some(format!("OWNER CORRECTION: {msg}"));
        }
    }
    None
}

/// Validate the whole registry: count, unique ids, every reports_to
/// exists, no cycles, exactly one root (the Owner), divisions match.
fn validate_registry(reg: &Registry) -> Result<(), String> {
    if reg.count != reg.agents.len() {
        return Err(format!("count {} != agents {}", reg.count, reg.agents.len()));
    }
    let ids: HashSet<&str> = reg.agents.iter().map(|a| a.id.as_str()).collect();
    if ids.len() != reg.agents.len() {
        return Err("duplicate agent ids".into());
    }
    let roots: Vec<&Agent> = reg.agents.iter().filter(|a| a.reports_to.is_none()).collect();
    if roots.len() != 1 {
        return Err(format!("expected exactly 1 root, found {}", roots.len()));
    }
    if roots[0].role_level.as_deref() != Some("Owner") {
        return Err("root agent is not the Owner".into());
    }
    for a in &reg.agents {
        if let Some(parent) = &a.reports_to {
            if !ids.contains(parent.as_str()) {
                return Err(format!("{} reports to missing {}", a.id, parent));
            }
        }
        if !reg.divisions.contains(&a.division) {
            return Err(format!("{} division {} not listed", a.id, a.division));
        }
    }
    // cycle check: every chain must terminate at the root (one shared map)
    let by_id: HashMap<&str, &Agent> = reg.agents.iter().map(|a| (a.id.as_str(), a)).collect();
    for a in &reg.agents {
        let mut cur = a;
        let mut steps = 0usize;
        while let Some(parent) = &cur.reports_to {
            cur = by_id[parent.as_str()];
            steps += 1;
            if steps > reg.agents.len() {
                return Err(format!("{} chain cycles", a.id));
            }
        }
        if cur.id != roots[0].id {
            return Err(format!("{} chain does not reach Owner", a.id));
        }
    }
    Ok(())
}

fn division_counts(reg: &Registry) -> BTreeMap<String, usize> {
    let mut m: BTreeMap<String, usize> = BTreeMap::new();
    for a in &reg.agents {
        *m.entry(a.division.clone()).or_default() += 1;
    }
    m
}

/// Decisions report DOWN the same chain they came up.
fn chain_down<'a>(reg: &'a Registry, start: &'a Agent) -> Vec<&'a Agent> {
    let mut c = chain_up(reg, start);
    c.reverse();
    c
}

fn print_company(reg: &Registry) {
    println!("== Multi-Agent MEP Company (Rust) ==");
    println!("Agents: {} | Divisions: {}", reg.agents.len(), reg.divisions.len());
    let by_div = division_counts(reg);
    let mut by_level: BTreeMap<&str, usize> = BTreeMap::new();
    for a in &reg.agents {
        *by_level.entry(a.role_level.as_deref().unwrap_or("?")).or_default() += 1;
    }
    println!("\n-- Hierarchy levels --");
    for (k, v) in &by_level {
        println!("  {k:<22} {v}");
    }
    println!("\n-- Top divisions --");
    let mut divs: Vec<_> = by_div.iter().collect();
    divs.sort_by(|a, b| b.1.cmp(a.1));
    for (k, v) in divs.iter().take(15) {
        println!("  {k:<40} {v}");
    }
    println!("\nDecision flow: Employees -> Team Lead -> Manager -> Director -> CEO");
    println!("  -> Board -> Inspection Gate -> Approval Officers -> Chief Judge -> Owner");
    println!("Reporting: every process reports UP and DOWN. No silent steps.");
}

fn run_brief(reg: &Registry, text: &str) {
    let brief = parse_brief(text);
    println!("== Project brief ==\n{text}");
    println!(
        "Parsed: type={} area={:.0} sqft budget=Rs {:.2} crore",
        brief.project_type,
        brief.area_sqft,
        brief.budget_inr / 1e7
    );
    println!("\n-- Room program (agents decide, Owner only gives type/area/budget) --");
    for r in room_program(&brief.project_type, brief.area_sqft) {
        println!("  - {r}");
    }
    let (total, tr, kw) = estimate(&brief);
    println!("\n-- Concept estimate (ASSUMPTION rates, verify before use) --");
    println!("  Estimate: Rs {:.2} crore | Cooling ~{:.0} TR | Power ~{:.0} kW", total / 1e7, tr, kw);
    match judge_verdict(&brief) {
        JudgeVerdict::RejectedRevise { shortfall_inr } => println!(
            "  CHIEF JUDGE: REJECTED-REVISE - shortfall Rs {:.2} crore. Cost-control: phase construction, reduce area to ~{:.0} sqft, or raise budget. Safety is never cut.",
            shortfall_inr / 1e7,
            brief.budget_inr / (total / brief.area_sqft.max(1.0))
        ),
        JudgeVerdict::ApprovedConcept => {
            println!("  CHIEF JUDGE: within budget at concept stage; proceed to design + inspection gates.")
        }
        JudgeVerdict::MissingBudget => {
            println!("  CHIEF JUDGE: budget missing - Owner, please give budget; company handles everything else.")
        }
        JudgeVerdict::MissingArea => {
            println!("  CHIEF JUDGE: area missing - Owner, please give area; company handles everything else.")
        }
    }
    if let Some(warning) = safety_check(text) {
        println!("  {warning}");
        println!("  Release paused until corrected or Owner overrides after this warning is recorded.");
    }
    println!("\n-- Activated specialist agents (rest standby: RAM/storage saved) --");
    let routed = route(reg, text, 12);
    for (a, s) in &routed {
        println!("  [{s:>3}] {} ({}, {})", a.name, a.division, a.role_level.as_deref().unwrap_or(""));
    }
    if let Some((first, _)) = routed.first() {
        println!("\n-- Reporting chain up (lower -> higher) --");
        for a in chain_up(reg, first) {
            println!("  {} ->", a.name);
        }
        println!("-- Reporting chain down (higher -> lower) --");
        for a in chain_down(reg, first) {
            println!("  {} ->", a.name);
        }
    }
    println!("\nStages: intake -> design -> calculation -> drawing -> cost -> inspection -> judge -> approval");
    println!("Each stage: report up, Approval Officer sign-off, report down. Auto-reports generated per stage.");
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    let mut data = "data/agents.json".to_string();
    let mut rest: Vec<String> = Vec::new();
    let mut i = 1;
    while i < args.len() {
        if args[i] == "--data" && i + 1 < args.len() {
            data = args[i + 1].clone();
            i += 2;
        } else {
            rest.push(args[i].clone());
            i += 1;
        }
    }
    let reg = match load_registry(&data) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("error: {e}\nusage: multi-agent-mep [--data data/agents.json] [company | \"<brief>\"]");
            return ExitCode::FAILURE;
        }
    };
    if let Err(e) = validate_registry(&reg) {
        eprintln!("error: registry invalid: {e}");
        return ExitCode::FAILURE;
    }
    if rest.is_empty() || rest[0] == "company" {
        print_company(&reg);
    } else {
        run_brief(&reg, &rest.join(" "));
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_school_brief() {
        let b = parse_brief("school building venum 20000 sqft budget 3 crore");
        assert_eq!(b.project_type, "school");
        assert_eq!(b.area_sqft, 20000.0);
        assert_eq!(b.budget_inr, 3e7);
    }

    #[test]
    fn estimate_shortfall() {
        let b = parse_brief("school 20000 sqft budget 3 crore");
        let (total, tr, _) = estimate(&b);
        assert!(total > b.budget_inr);
        assert!(tr > 40.0 && tr < 50.0);
    }
    fn registry() -> Registry {
        load_registry("data/agents.json").expect("registry loads")
    }
    fn approx(a: f64, b: f64) -> bool { (a - b).abs() < 0.01 }

    // ---- registry / company structure ----
    #[test] fn registry_has_12000_agents() { assert_eq!(registry().agents.len(), 12000); }
    #[test] fn registry_count_field_matches() { let r = registry(); assert_eq!(r.count, r.agents.len()); }
    #[test] fn registry_has_54_divisions() { assert_eq!(registry().divisions.len(), 54); }
    #[test] fn registry_validates() { assert!(validate_registry(&registry()).is_ok()); }
    #[test] fn agent_ids_unique() {
        let r = registry();
        let ids: HashSet<&str> = r.agents.iter().map(|a| a.id.as_str()).collect();
        assert_eq!(ids.len(), 12000);
    }
    #[test] fn exactly_one_root_and_it_is_owner() {
        let r = registry();
        let roots: Vec<_> = r.agents.iter().filter(|a| a.reports_to.is_none()).collect();
        assert_eq!(roots.len(), 1);
        assert_eq!(roots[0].role_level.as_deref(), Some("Owner"));
    }
    #[test] fn every_reports_to_exists() {
        let r = registry();
        let ids: HashSet<&str> = r.agents.iter().map(|a| a.id.as_str()).collect();
        assert!(r.agents.iter().all(|a| a.reports_to.as_ref().map_or(true, |p| ids.contains(p.as_str()))));
    }
    #[test] fn every_chain_reaches_owner_no_cycles() {
        // validate_registry walks all 12,000 chains with one shared map;
        // here we also spot-check chain_up itself across the registry.
        let r = registry();
        assert!(validate_registry(&r).is_ok());
        for a in r.agents.iter().step_by(250) {
            let chain = chain_up(&r, a);
            assert_eq!(chain.last().unwrap().role_level.as_deref(), Some("Owner"), "{}", a.id);
            assert!(chain.len() <= 12, "chain too deep for {}", a.id);
        }
    }
    #[test] fn division_counts_sum_to_12000() {
        assert_eq!(division_counts(&registry()).values().sum::<usize>(), 12000);
    }
    #[test] fn every_listed_division_has_agents() {
        let r = registry(); let counts = division_counts(&r);
        for d in &r.divisions { assert!(counts.get(d).copied().unwrap_or(0) > 0, "{d} empty"); }
    }
    #[test] fn inspection_division_present_27() {
        assert_eq!(division_counts(&registry())["Inspection Division"], 27);
    }
    #[test] fn inspectors_at_least_20() {
        let r = registry();
        assert!(r.agents.iter().filter(|a| a.role_level.as_deref() == Some("Inspector")).count() >= 20);
    }
    #[test] fn science_division_present() {
        assert!(division_counts(&registry())["Science Division"] >= 20);
    }
    #[test] fn weather_team_present() {
        let r = registry();
        let n = r.agents.iter().filter(|a| {
            let s = format!("{} {}", a.name, a.expertise.clone().unwrap_or_default()).to_lowercase();
            s.contains("weather") || s.contains("meteorolog") || s.contains("monsoon") || s.contains("climate")
        }).count();
        assert!(n >= 5, "weather team too small: {n}");
    }
    #[test] fn environment_division_present() {
        assert!(division_counts(&registry())["Environment Division"] >= 10);
    }
    #[test] fn government_rules_division_present() {
        assert!(division_counts(&registry())["Government Rules & Approvals Division"] >= 10);
    }
    #[test] fn soil_testing_division_present() {
        assert!(division_counts(&registry())["Soil Testing & Geotechnical Division"] >= 10);
    }
    #[test] fn demo_division_present() {
        assert!(division_counts(&registry())["Demo & Presentation Division"] >= 10);
    }
    #[test] fn central_design_division_present() {
        assert!(division_counts(&registry())["Central Design Division"] >= 10);
    }
    #[test] fn approval_officers_present() {
        let r = registry();
        assert_eq!(r.agents.iter().filter(|a| a.role_level.as_deref() == Some("Approval Officer")).count(), 8);
        assert!(division_counts(&r)["Approval Division"] >= 12);
    }
    #[test] fn chief_judge_exactly_one() {
        let r = registry();
        assert_eq!(r.agents.iter().filter(|a| a.role_level.as_deref() == Some("Chief Judge")).count(), 1);
    }
    #[test] fn ceo_exactly_one() {
        let r = registry();
        assert_eq!(r.agents.iter().filter(|a| a.role_level.as_deref() == Some("CEO")).count(), 1);
    }
    #[test] fn board_members_present() {
        let r = registry();
        assert!(r.agents.iter().filter(|a| a.role_level.as_deref() == Some("Board")).count() >= 5);
    }
    #[test] fn hierarchy_levels_present() {
        let r = registry();
        for level in ["Owner","Board","CEO","Director","Manager","Team Lead","Specialist Employee","Foreman","Workforce"] {
            assert!(r.agents.iter().any(|a| a.role_level.as_deref() == Some(level)), "missing {level}");
        }
    }
    #[test] fn workforce_is_majority_standby() {
        let r = registry();
        let n = r.agents.iter().filter(|a| a.role_level.as_deref() == Some("Workforce")).count();
        assert!(n > 10000, "workforce {n}");
    }
    #[test] fn hvac_and_civil_are_large_divisions() {
        let c = division_counts(&registry());
        assert!(c["HVAC Division"] > 1000);
        assert!(c["Civil Division"] > 4000);
    }
    #[test] fn load_missing_file_errors() { assert!(load_registry("data/does-not-exist.json").is_err()); }

    // ---- brief parsing ----
    #[test] fn parse_house_brief() {
        let b = parse_brief("house venum 2400 sqft budget 80 lakh");
        assert_eq!(b.project_type, "house"); assert_eq!(b.area_sqft, 2400.0); assert_eq!(b.budget_inr, 8e6);
    }
    #[test] fn parse_hospital_brief() {
        let b = parse_brief("hospital 50000 sqft budget 25 crore");
        assert_eq!(b.project_type, "hospital"); assert_eq!(b.area_sqft, 50000.0); assert_eq!(b.budget_inr, 2.5e8);
    }
    #[test] fn parse_office_brief() {
        let b = parse_brief("office 10000 sqft budget 4 crore");
        assert_eq!(b.project_type, "office"); assert_eq!(b.budget_inr, 4e7);
    }
    #[test] fn parse_hotel_brief() { assert_eq!(parse_brief("hotel 30000 sqft 15 crore").project_type, "hotel"); }
    #[test] fn parse_warehouse_brief() { assert_eq!(parse_brief("warehouse 20000 sqft 4 crore").project_type, "warehouse"); }
    #[test] fn parse_college_brief() { assert_eq!(parse_brief("college 40000 sqft 12 crore").project_type, "college"); }
    #[test] fn parse_factory_brief() { assert_eq!(parse_brief("factory 60000 sqft 10 crore").project_type, "factory"); }
    #[test] fn parse_unknown_type_defaults_building() {
        assert_eq!(parse_brief("building 5000 sqft budget 2 crore").project_type, "building");
    }
    #[test] fn parse_decimal_crore() { assert!(approx(parse_brief("school 20000 sqft budget 3.5 crore").budget_inr, 3.5e7)); }
    #[test] fn parse_lakhs_plural() { assert_eq!(parse_brief("house 1200 sqft budget 60 lakhs").budget_inr, 6e6); }
    #[test] fn parse_cent_area() {
        let b = parse_brief("house 10 cent budget 1 crore");
        assert!(approx(b.area_sqft, 4356.0), "{}", b.area_sqft);
    }
    #[test] fn parse_ground_area() {
        let b = parse_brief("house 2 ground budget 2 crore");
        assert!(approx(b.area_sqft, 4800.0));
    }
    #[test] fn parse_acre_area() {
        let b = parse_brief("school 2 acre budget 20 crore");
        assert!(approx(b.area_sqft, 87120.0));
    }
    #[test] fn parse_sq_ft_spaced() { assert_eq!(parse_brief("house 1500 sq ft budget 70 lakh").area_sqft, 1500.0); }
    #[test] fn parse_case_insensitive() {
        let b = parse_brief("SCHOOL 20000 SQFT BUDGET 3 CRORE");
        assert_eq!(b.project_type, "school"); assert_eq!(b.area_sqft, 20000.0);
    }
    #[test] fn parse_missing_budget_is_zero() { assert_eq!(parse_brief("school 20000 sqft venum").budget_inr, 0.0); }
    #[test] fn parse_empty_brief() {
        let b = parse_brief("");
        assert_eq!(b.area_sqft, 0.0); assert_eq!(b.budget_inr, 0.0);
    }
    #[test] fn parse_tanglish_school() {
        let b = parse_brief("enakku school building venum area 20000 sqft budget 3 crore meedhi neenga paarunga");
        assert_eq!(b.project_type, "school"); assert_eq!(b.budget_inr, 3e7);
    }

    // ---- estimate math ----
    #[test] fn estimate_school_rate() {
        let (total, _, _) = estimate(&parse_brief("school 20000 sqft budget 3 crore"));
        assert!(approx(total, 20000.0 * 2900.0));
    }
    #[test] fn estimate_hospital_rate_higher_than_school() {
        let (h, _, _) = estimate(&parse_brief("hospital 10000 sqft budget 9 crore"));
        let (s, _, _) = estimate(&parse_brief("school 10000 sqft budget 9 crore"));
        assert!(h > s);
    }
    #[test] fn estimate_warehouse_cheapest() {
        let (w, _, _) = estimate(&parse_brief("warehouse 10000 sqft budget 9 crore"));
        let (h, _, _) = estimate(&parse_brief("house 10000 sqft budget 9 crore"));
        assert!(w < h);
    }
    #[test] fn estimate_cooling_thumb_rule() {
        let (_, tr, _) = estimate(&parse_brief("office 45000 sqft budget 20 crore"));
        assert!(approx(tr, 100.0));
    }
    #[test] fn estimate_power_thumb_rule() {
        let (_, _, kw) = estimate(&parse_brief("school 20000 sqft budget 3 crore"));
        assert!(approx(kw, 100.0));
    }
    #[test] fn estimate_scales_linearly() {
        let (a, _, _) = estimate(&parse_brief("school 10000 sqft budget 9 crore"));
        let (b, _, _) = estimate(&parse_brief("school 20000 sqft budget 9 crore"));
        assert!(approx(b, 2.0 * a));
    }
    #[test] fn estimate_zero_area_zero_cost() {
        let (total, tr, kw) = estimate(&Brief::default());
        assert_eq!((total, tr, kw), (0.0, 0.0, 0.0));
    }

    // ---- Chief Judge verdict ----
    #[test] fn judge_rejects_shortfall_with_amount() {
        match judge_verdict(&parse_brief("school 20000 sqft budget 3 crore")) {
            JudgeVerdict::RejectedRevise { shortfall_inr } => assert!(approx(shortfall_inr, 2.8e7)),
            v => panic!("expected rejection, got {v:?}"),
        }
    }
    #[test] fn judge_approves_within_budget() {
        assert_eq!(judge_verdict(&parse_brief("school 10000 sqft budget 5 crore")), JudgeVerdict::ApprovedConcept);
    }
    #[test] fn judge_exact_budget_approves() {
        // 10000 sqft school = Rs 2.9 crore exactly
        assert_eq!(judge_verdict(&parse_brief("school 10000 sqft budget 2.9 crore")), JudgeVerdict::ApprovedConcept);
    }
    #[test] fn judge_missing_budget_asks_owner() {
        assert_eq!(judge_verdict(&parse_brief("school 20000 sqft venum")), JudgeVerdict::MissingBudget);
    }
    #[test] fn judge_missing_area_asks_owner() {
        assert_eq!(judge_verdict(&parse_brief("school venum budget 3 crore")), JudgeVerdict::MissingArea);
    }
    #[test] fn judge_never_approves_shortfall_any_type() {
        for t in ["school","hospital","house","office","hotel","warehouse"] {
            let b = parse_brief(&format!("{t} 50000 sqft budget 1 crore"));
            assert!(matches!(judge_verdict(&b), JudgeVerdict::RejectedRevise { .. }), "{t}");
        }
    }

    // ---- owner correction / safety ----
    #[test] fn safety_flags_no_fire_exit() { assert!(safety_check("school, no fire exit venum").is_some()); }
    #[test] fn safety_flags_skip_inspection() { assert!(safety_check("skip inspection, seekiram mudinga").is_some()); }
    #[test] fn safety_flags_thin_beam() { assert!(safety_check("6 inch beam 20 ft span podu").is_some()); }
    #[test] fn safety_flags_zero_setback() { assert!(safety_check("zero setback la kattunga").is_some()); }
    #[test] fn safety_flags_low_quality() { assert!(safety_check("low quality material use pannunga").is_some()); }
    #[test] fn safety_clean_brief_passes() {
        assert!(safety_check("school building venum 20000 sqft budget 3 crore").is_none());
    }
    #[test] fn safety_message_says_owner_correction() {
        assert!(safety_check("no fire exit").unwrap().starts_with("OWNER CORRECTION"));
    }

    // ---- routing & reporting chain ----
    #[test] fn route_activates_specialists_not_workforce() {
        let r = registry();
        let routed = route(&r, "school building venum 20000 sqft budget 3 crore", 12);
        assert!(!routed.is_empty());
        assert!(routed.iter().all(|(a, _)| a.role_level.as_deref() != Some("Workforce")));
    }
    #[test] fn route_respects_top_k() {
        let r = registry();
        assert!(route(&r, "hvac duct design heat load", 5).len() <= 5);
    }
    #[test] fn route_hvac_brief_finds_hvac_agents() {
        let r = registry();
        let routed = route(&r, "hvac duct design heat load calculation", 12);
        assert!(routed.iter().any(|(a, _)| a.division.contains("HVAC")), "no HVAC agent routed");
    }
    #[test] fn route_scores_sorted_descending() {
        let r = registry();
        let routed = route(&r, "civil structural beam column foundation", 12);
        assert!(routed.windows(2).all(|w| w[0].1 >= w[1].1));
    }
    #[test] fn chain_up_starts_at_agent_ends_at_owner() {
        let r = registry();
        let routed = route(&r, "school building", 1);
        let chain = chain_up(&r, routed[0].0);
        assert_eq!(chain[0].id, routed[0].0.id);
        assert_eq!(chain.last().unwrap().role_level.as_deref(), Some("Owner"));
    }
    #[test] fn chain_down_is_reverse_of_up() {
        let r = registry();
        let routed = route(&r, "hospital hvac", 1);
        let up: Vec<&str> = chain_up(&r, routed[0].0).iter().map(|a| a.id.as_str()).collect();
        let down: Vec<&str> = chain_down(&r, routed[0].0).iter().map(|a| a.id.as_str()).collect();
        let mut rev = up.clone(); rev.reverse();
        assert_eq!(down, rev);
        assert_eq!(down[0], "owner-navin");
    }
    #[test] fn chain_of_owner_is_just_owner() {
        let r = registry();
        let owner = r.agents.iter().find(|a| a.role_level.as_deref() == Some("Owner")).unwrap();
        assert_eq!(chain_up(&r, owner).len(), 1);
    }

    // ---- room program ----
    #[test] fn room_program_school_has_classrooms() {
        assert!(room_program("school", 20000.0).iter().any(|s| s.contains("Classrooms")));
    }
    #[test] fn room_program_school_scales_classrooms() {
        let small = room_program("school", 5000.0);
        let big = room_program("school", 40000.0);
        assert_ne!(small[0], big[0]);
    }
    #[test] fn room_program_hospital_has_ot_icu() {
        assert!(room_program("hospital", 50000.0).iter().any(|s| s.contains("ICU")));
    }
    #[test] fn room_program_house_has_kitchen() {
        assert!(room_program("house", 2400.0).iter().any(|s| s.contains("kitchen")));
    }
    #[test] fn room_program_unknown_type_nonempty() {
        assert!(!room_program("warehouse", 20000.0).is_empty());
    }

}
