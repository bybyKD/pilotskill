use skillpilot::benchmark::{Suite, run};
use std::process::Command;

#[test]
fn offline_reports_are_consistent_and_bounded() {
    assert!(run(Suite::All, 0).is_err());
    assert!(run(Suite::All, 201).is_err());
    let report = run(Suite::All, 1).unwrap();
    assert_eq!(report.suites.len(), 3);
    // These synthetic suites are regression checks, not independent accuracy estimates.
    for (suite, minimum) in report.suites.iter().zip([24, 15, 23]) {
        assert!(suite.exact_cases >= minimum, "{} regressed", suite.suite);
        assert_eq!(suite.prohibited_hits, 0, "{} regressed", suite.suite);
    }
    for suite in report.suites {
        assert!(suite.cases > 0);
        assert_eq!(suite.exact_cases + suite.mismatches.len(), suite.cases);
        assert_eq!(
            suite.covered_groups + suite.missed_groups,
            suite.required_groups
        );
        assert_eq!(suite.first_pass.samples, suite.cases);
        assert_eq!(suite.warm.samples, suite.cases);
        assert!(suite.warm.p50_us <= suite.warm.p95_us);
    }
}

#[test]
fn benchmark_does_not_create_a_registry() {
    let temp = tempfile::tempdir().unwrap();
    let db = temp.path().join("unused.sqlite3");
    let output = Command::new(env!("CARGO_BIN_EXE_skillpilot"))
        .arg("--db")
        .arg(&db)
        .args(["benchmark", "--suite", "core", "--iterations", "1"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["suites"][0]["suite"], "core-v1");
    assert!(!db.exists());
}
