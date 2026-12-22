pub mod ast;
pub mod checker;
pub mod lexer;
pub mod parser;
pub mod runtime;

pub use checker::{check, CheckResult, Diagnostic, Severity};

use lexer::Lexer;
use parser::Parser;

/// A file opts into v1 with a `crux 1;` pragma at the top. Files without the
/// pragma keep using the v0.3 checker so the two surfaces can coexist while the
/// rewrite lands.
pub fn is_v1_source(source: &str) -> bool {
    for line in source.lines() {
        let line = line.trim_start_matches('\u{feff}').trim();
        if line.is_empty() || line.starts_with("//") {
            continue;
        }
        return line.starts_with("crux 1;") || line.starts_with("crux 1 ");
    }
    false
}

pub fn parse_source(source: &str) -> Result<ast::Program, Diagnostic> {
    let tokens = Lexer::new(source).tokenize().map_err(|e| Diagnostic {
        code: "E_SYNTAX".into(),
        severity: Severity::Error,
        message: e.message,
        span: e.span,
        help: None,
    })?;
    Parser::new(tokens).parse().map_err(|e| Diagnostic {
        code: "E_SYNTAX".into(),
        severity: Severity::Error,
        message: e.message,
        span: e.span,
        help: None,
    })
}

pub fn check_source(source: &str, strict: bool) -> Result<CheckResult, Diagnostic> {
    let program = parse_source(source)?;
    Ok(check(&program, strict))
}

#[cfg(test)]
mod tests {
    use super::*;

    const RESEARCH: &str = include_str!("../../../examples/v1/research.cx");
    const BAD_EFFECT: &str = include_str!("../../../examples/v1/bad_effect.cx");
    const BAD_DELEGATION: &str = include_str!("../../../examples/v1/bad_delegation.cx");
    const BAD_BOUNDS: &str = include_str!("../../../examples/v1/bad_bounds.cx");
    const BAD_PROVIDER: &str = include_str!("../../../examples/v1/bad_provider.cx");
    const BAD_TYPE: &str = include_str!("../../../examples/v1/bad_type.cx");
    const BAD_BUDGET: &str = include_str!("../../../examples/v1/bad_budget.cx");
    const BAD_BUDGET_INVALID: &str = include_str!("../../../examples/v1/bad_budget_invalid.cx");

    fn codes(source: &str) -> Vec<String> {
        let result = check_source(source, false).expect("source should parse");
        result.diagnostics.into_iter().map(|d| d.code).collect()
    }

    #[test]
    fn v1_research_example_checks() {
        let result = check_source(RESEARCH, false).expect("source should parse");
        assert!(!result.has_errors(), "diagnostics: {:?}", result.diagnostics);
        assert!(result.checked_declarations >= 6);
    }

    #[test]
    fn v1_bad_effect_is_reported() {
        assert!(codes(BAD_EFFECT).contains(&"E_EFFECT_UNCOVERED".to_string()));
    }

    #[test]
    fn v1_bad_delegation_is_reported() {
        assert!(codes(BAD_DELEGATION).contains(&"E_DELEGATION".to_string()));
    }

    #[test]
    fn v1_bad_bounds_is_reported() {
        assert!(codes(BAD_BOUNDS).contains(&"E_BOUNDS_UNPROVEN".to_string()));
    }

    #[test]
    fn v1_bad_provider_is_reported() {
        assert!(codes(BAD_PROVIDER).contains(&"E_TEST_EFFECT_UNPROVIDED".to_string()));
    }

    #[test]
    fn v1_bad_type_is_reported() {
        assert!(codes(BAD_TYPE).contains(&"E_TYPE_MISMATCH".to_string()));
    }

    #[test]
    fn v1_invalid_budget_is_reported() {
        assert!(codes(BAD_BUDGET_INVALID).contains(&"E_BUDGET_INVALID".to_string()));
    }

    #[test]
    fn v1_mock_run_passes_research() {
        let summary = runtime::run_mock(RESEARCH).expect("mock run should pass");
        assert!(summary.contains("mock run passed"));
    }

    #[test]
    fn v1_mock_run_enforces_budget_before_dispatch() {
        let err = runtime::run_mock(BAD_BUDGET).expect_err("budget should be exceeded");
        assert!(err.contains("budget_exceeded"), "error: {err}");
    }

    #[test]
    fn v1_tests_run_with_substituted_providers() {
        let summary = runtime::run_tests(RESEARCH).expect("tests should pass");
        assert!(summary.contains("1 test(s) passed"));
    }

    #[test]
    fn v1_detects_v1_pragma() {
        assert!(is_v1_source("// comment\ncrux 1;\nagent A {}"));
        assert!(!is_v1_source("agent A capabilities[search] {}"));
    }
}
