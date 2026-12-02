//! The rule table in README.md is the documentation of what the checker
//! enforces, so it has to list every rule with its current wording.

use thdcheck::report::ALL_RULES;

#[test]
fn readme_lists_every_rule() {
    let readme = include_str!("../README.md");
    for rule in ALL_RULES {
        let row = format!("| `{}` | {} | {}, {} |", rule.id, rule.title, rule.basis.name(), rule.reference);
        assert!(readme.contains(&row), "README.md is missing or out of date for:\n{row}");
    }
    let rules = readme.split("\n## Rules\n").nth(1).expect("README.md has a Rules section");
    assert_eq!(rules.matches("\n| `").count(), ALL_RULES.len(), "README.md lists a rule that no longer exists");
}
