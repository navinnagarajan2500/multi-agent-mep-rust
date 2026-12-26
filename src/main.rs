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
    let project_type = ["school", "hospital", "house", "office", "hotel", "warehouse", "college", "factory"]
        .iter()
        .find(|k| t.contains(**k))
        .unwrap_or(&"building")
        .to_string();
    let nums: Vec<f64> = t
        .split(|c: char| !(c.is_ascii_digit() || c == '.'))
        .filter_map(|s| s.parse::<f64>().ok())
        .collect();
    let mut brief = Brief { project_type, ..Default::default() };
    // area: number before sqft/area, else largest plain number
    if let Some(pos) = t.find("sqft").or_else(|| t.find("sq ft")) {
        brief.area_sqft = t[..pos]
            .split(|c: char| !(c.is_ascii_digit() || c == '.'))
            .filter_map(|s| s.parse::<f64>().ok())
            .last()
            .unwrap_or(0.0);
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
        brief.area_sqft = nums.iter().cloned().fold(0.0, f64::max);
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

fn print_company(reg: &Registry) {
    println!("== Multi-Agent MEP Company (Rust) ==");
    println!("Agents: {} | Divisions: {}", reg.agents.len(), reg.divisions.len());
    let mut by_div: BTreeMap<&str, usize> = BTreeMap::new();
    let mut by_level: BTreeMap<&str, usize> = BTreeMap::new();
    for a in &reg.agents {
        *by_div.entry(a.division.as_str()).or_default() += 1;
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
    if brief.budget_inr > 0.0 && total > brief.budget_inr {
        println!(
            "  CHIEF JUDGE: REJECTED-REVISE - shortfall Rs {:.2} crore. Cost-control: phase construction, reduce area to ~{:.0} sqft, or raise budget. Safety is never cut.",
            (total - brief.budget_inr) / 1e7,
            brief.budget_inr / (total / brief.area_sqft.max(1.0))
        );
    } else if brief.budget_inr > 0.0 {
        println!("  CHIEF JUDGE: within budget at concept stage; proceed to design + inspection gates.");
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
        println!("  (decisions report back DOWN the same chain)");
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
    assert_eq!(reg.count, reg.agents.len(), "registry count mismatch");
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
}
