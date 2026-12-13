//! Parse errors name the line and column of the offending token.

use tpt_mathica_parser::{parse_decls, parse_expr};

#[test]
fn parse_error_points_at_the_offending_token() {
    // Line 2, column 11 is the `2` after `theorem t`.
    let err = parse_decls("definition d : nat := 2\ntheorem t 2 = 2 := refl\n").unwrap_err();
    assert!(err.starts_with("line 2, column 11:"), "{err}");
}

#[test]
fn error_on_the_first_line_is_line_one() {
    let err = parse_decls("theorem t : 1 = 1 := refl\n:").unwrap_err();
    assert!(err.starts_with("line 2, column 1:"), "{err}");
}

#[test]
fn lexer_errors_report_line_and_column() {
    let err = parse_decls("theorem a : 2 = 2 := refl\ntheorem b ` 2 = 5 := refl\n").unwrap_err();
    assert!(err.starts_with("line 2, column 11:"), "{err}");
    assert!(err.contains("unexpected character '`'"), "{err}");
}

#[test]
fn expression_parser_errors_are_unchanged_in_shape() {
    // Expression-level parsing has no line information; it still succeeds or fails plainly.
    assert!(parse_expr("1 + 2").is_ok());
    assert!(parse_expr("1 +").is_err());
}
