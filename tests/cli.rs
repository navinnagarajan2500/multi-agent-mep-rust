//! Integration tests: run the real binary end-to-end.
use std::process::{Command, Output};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_multi-agent-mep"))
        .args(args)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("binary runs")
}
fn stdout(o: &Output) -> String { String::from_utf8_lossy(&o.stdout).into_owned() }

#[test]
fn cli_company_shows_12000_agents_54_divisions() {
    let o = run(&["company"]);
    assert!(o.status.success());
    let s = stdout(&o);
    assert!(s.contains("Agents: 12000"), "{s}");
    assert!(s.contains("Divisions: 54"), "{s}");
}

#[test]
fn cli_company_shows_hierarchy_and_reporting() {
    let s = stdout(&run(&["company"]));
    assert!(s.contains("Chief Judge"));
    assert!(s.contains("reports UP and DOWN"));
}

#[test]
fn cli_school_brief_judge_rejects_shortfall() {
    let o = run(&["school building venum 20000 sqft budget 3 crore"]);
    assert!(o.status.success());
    let s = stdout(&o);
    assert!(s.contains("type=school"), "{s}");
    assert!(s.contains("REJECTED-REVISE"), "{s}");
    assert!(s.contains("shortfall Rs 2.80 crore"), "{s}");
}

#[test]
fn cli_school_brief_shows_rooms_estimate_and_chain() {
    let s = stdout(&run(&["school building venum 20000 sqft budget 3 crore"]));
    assert!(s.contains("Classrooms"));
    assert!(s.contains("44 TR") || s.contains("TR"));
    assert!(s.contains("Reporting chain up"));
    assert!(s.contains("Reporting chain down"));
    assert!(s.contains("Activated specialist agents"));
}

#[test]
fn cli_hospital_brief_within_budget() {
    let s = stdout(&run(&["hospital 50000 sqft budget 25 crore"]));
    assert!(s.contains("type=hospital"), "{s}");
    assert!(s.contains("within budget"), "{s}");
}

#[test]
fn cli_house_cent_brief() {
    let s = stdout(&run(&["house 10 cent budget 1 crore"]));
    assert!(s.contains("type=house"), "{s}");
    assert!(s.contains("area=4356 sqft"), "{s}");
}

#[test]
fn cli_missing_budget_asks_owner() {
    let s = stdout(&run(&["school 20000 sqft venum"]));
    assert!(s.contains("budget missing"), "{s}");
}

#[test]
fn cli_wrong_instruction_owner_correction() {
    let s = stdout(&run(&["school 20000 sqft budget 10 crore no fire exit"]));
    assert!(s.contains("OWNER CORRECTION"), "{s}");
    assert!(s.contains("Release paused"), "{s}");
}

#[test]
fn cli_bad_data_path_fails_cleanly() {
    let o = run(&["--data", "data/nope.json", "company"]);
    assert!(!o.status.success());
    assert!(String::from_utf8_lossy(&o.stderr).contains("error"));
}

#[test]
fn cli_no_args_shows_company() {
    let o = run(&[]);
    assert!(o.status.success());
    assert!(stdout(&o).contains("Multi-Agent MEP Company"));
}
